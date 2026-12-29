//! Usage telemetry, the same events the app sends: swipes, searches,
//! suggestion and Swipe select signals, removals, pile ends and handled
//! errors in one batch, plus the crash report a panic leaves for the next
//! load.
//!
//! The buffer is zwipe-ui's [`SharedUsageBuffer`], tagged `web` with this
//! build's version. It goes out every 30 seconds, when the tab goes to the
//! background or its page is left, reloaded or closed, and before a search
//! or a Clear skips, and is emptied unsent when the session ends. A failed
//! send drops the batch.

use std::time::Duration;

#[cfg(any(target_arch = "wasm32", test))]
use chrono::DateTime;
use chrono::Utc;
use dioxus::prelude::*;
use uuid::Uuid;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::closure::Closure;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::platform::ClientPlatform;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::http::contracts::metrics::HttpCrashReport;
#[cfg(any(target_arch = "wasm32", test))]
use zwipe_ui::session::{self, Freshness};
use zwipe_ui::telemetry::vocabulary::Screen;
use zwipe_ui::telemetry::{Failure, SharedUsageBuffer};

use crate::config::APP_VERSION;
use crate::inbound::session::ensure_fresh::ensure_fresh;
#[cfg(target_arch = "wasm32")]
use crate::outbound::leaving;
use crate::outbound::storage::{BrowserStorage, Storage};
use crate::outbound::timer;

/// Time between flushes while the page is open.
const FLUSH_INTERVAL: Duration = Duration::from_secs(30);

/// The `localStorage` key a panic leaves its crash report under.
const CRASH_KEY: &str = "zwipe.crash";

/// Sends `true` each time the tab goes to the background.
const HIDDEN_JS: &str = "document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'hidden') dioxus.send(true); });";

/// The screen a screen's handled errors are reported under. Each screen
/// provides it once with [`use_telemetry_screen`]; [`use_authed`](crate::inbound::chrome::authed::use_authed)
/// and the shared components under it read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TelemetryScreen(pub Screen);

/// Names the screen this component and everything under it reports
/// errors under.
pub fn use_telemetry_screen(screen: Screen) {
    use_context_provider(|| TelemetryScreen(screen));
}

/// The reporting screen's stored name, or `""` outside any screen.
pub fn screen_name() -> &'static str {
    try_consume_context::<TelemetryScreen>().map_or("", |s| s.0.as_str())
}

/// The shared usage buffer, in a `Copy` handle closures and spawned tasks
/// capture freely. The root owns the handle, one for the whole app, so a write
/// that fails after its screen has gone can still report it.
pub fn use_usage() -> Signal<SharedUsageBuffer> {
    let buffer: SharedUsageBuffer = use_context();
    use_hook(move || {
        try_consume_context::<Signal<SharedUsageBuffer>>().unwrap_or_else(|| {
            dioxus::core::provide_root_context(Signal::new_in_scope(buffer, ScopeId::ROOT))
        })
    })
}

/// The report a failed request makes.
pub fn failure(error: &ClientError) -> Failure {
    match error {
        ClientError::Network(_) => Failure::Network(error.to_string()),
        ClientError::Decode(detail) => Failure::Decode(detail.to_string()),
        api @ (ClientError::BadRequest(_)
        | ClientError::Unauthorized(_)
        | ClientError::Forbidden(_)
        | ClientError::NotFound(_)
        | ClientError::UnprocessableEntity(_)
        | ClientError::Conflict(_)
        | ClientError::PayloadTooLarge(_)
        | ClientError::TooManyRequests(_)
        | ClientError::InternalServerError(_)) => {
            Failure::Status(api.status().unwrap_or(500), api.to_string())
        }
    }
}

/// Sends everything buffered, when there is anything and a session to send
/// it under. Without one, or on a failed send, the batch is dropped.
pub async fn flush_once(
    usage: Signal<SharedUsageBuffer>,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
) {
    let batch = usage.peek().snapshot_and_zero();
    let Some(batch) = batch else {
        return;
    };
    let Ok(current) = ensure_fresh(session, client).await else {
        return;
    };
    let http = client.peek().clone();
    if let Err(e) = http.record_usage(&batch, &current).await {
        tracing::debug!(error = ?e, "usage flush failed; dropping batch");
    }
}

/// The session a leaving page can send under as it stands: signed in, with an access token that
/// still holds at `now`, since a refresh would outlast the page.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn usable(session: Option<Session>, now: DateTime<Utc>) -> Option<Session> {
    session.filter(|s| {
        session::freshness(s, now) != Freshness::Expired && s.access_token.expires_at > now
    })
}

/// Sends everything buffered from a page that may be gone in a moment: the same batch
/// [`flush_once`] sends, started before the browser's event returns and finished by the browser.
/// With no [`usable`] session the batch stays for the next flush.
#[cfg(target_arch = "wasm32")]
fn flush_leaving(
    usage: &SharedUsageBuffer,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
) {
    let Some(current) = usable(session.peek().clone(), Utc::now()) else {
        return;
    };
    let Some(batch) = usage.snapshot_and_zero() else {
        return;
    };
    let sent = client
        .peek()
        .record_usage_request(batch, &current)
        .is_ok_and(|request| leaving::fetch(&request).is_ok());
    if !sent {
        tracing::debug!("usage not sent on leaving; dropping batch");
    }
}

/// Runs [`flush_leaving`] each time the tab goes to the background and as its page is left,
/// reloaded or closed. The listeners last as long as the page.
#[cfg(target_arch = "wasm32")]
fn listen_for_leaving(
    usage: SharedUsageBuffer,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(document) = window.document() else {
        return;
    };
    let page = document.clone();
    let listener = Closure::<dyn Fn(web_sys::Event)>::new(move |event: web_sys::Event| {
        if event.type_() == "pagehide"
            || page.visibility_state() == web_sys::VisibilityState::Hidden
        {
            flush_leaving(&usage, session, client);
        }
    });
    let listen = listener.as_ref().unchecked_ref();
    let heard = document
        .add_event_listener_with_callback("visibilitychange", listen)
        .and_then(|()| window.add_event_listener_with_callback("pagehide", listen));
    if let Err(e) = heard {
        tracing::warn!("usage can't follow the page leaving: {e:?}");
    }
    listener.forget();
}

/// Provides the buffer, starts the flushes, empties it when the session
/// ends, and sends a crash report the last load left. Call once, in the
/// root, after the session context.
pub fn use_telemetry(session: Signal<Option<Session>>, client: Signal<ZwipeClient>) {
    let buffer = use_context_provider(|| SharedUsageBuffer::new(ClientPlatform::Web, APP_VERSION));
    #[cfg(target_arch = "wasm32")]
    {
        let buffer = buffer.clone();
        use_hook(move || listen_for_leaving(buffer, session, client));
    }
    let usage = use_signal(move || buffer);

    use_effect(move || {
        if session.read().is_none() {
            usage.peek().clear();
        }
    });

    use_future(move || async move {
        loop {
            timer::sleep(FLUSH_INTERVAL).await;
            flush_once(usage, session, client).await;
        }
    });

    use_future(move || async move {
        let mut hidden = document::eval(HIDDEN_JS);
        while hidden.recv::<bool>().await.is_ok() {
            flush_once(usage, session, client).await;
        }
    });

    use_hook(move || {
        let Some(report) = take_crash() else {
            return;
        };
        let http = client.peek().clone();
        spawn(async move {
            match http.record_crash(&report).await {
                Ok(()) => {
                    if let Err(e) = BrowserStorage.remove(CRASH_KEY) {
                        tracing::warn!("crash report sent but not cleared: {e}");
                    }
                    tracing::info!("crash report {} delivered", report.crash_id);
                }
                Err(e) => tracing::warn!("crash report send failed (will retry): {e}"),
            }
        });
    });
}

/// The crash report the last load left, if any.
fn take_crash() -> Option<HttpCrashReport> {
    let stored = BrowserStorage.read(CRASH_KEY)?;
    serde_json::from_str(&stored)
        .inspect_err(|e| tracing::warn!("stored crash report unreadable: {e}"))
        .ok()
}

/// Installs the panic hook, chained before the previous one: the first
/// panic of the page load writes its crash report to `localStorage` for the
/// next load to send. Call once, before launch.
pub fn install_panic_hook() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static REPORTED: AtomicBool = AtomicBool::new(false);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !REPORTED.swap(true, Ordering::Relaxed) {
            let report = HttpCrashReport {
                crash_id: Uuid::new_v4(),
                client_version: APP_VERSION.to_owned(),
                platform: ClientPlatform::Web,
                message: format!("{info}"),
                occurred_at: Utc::now(),
            }
            .clamped();
            if let Ok(json) = serde_json::to_string(&report) {
                let _ = BrowserStorage.write(CRASH_KEY, &json);
            }
        }
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures;

    /// A refusal that lands after its screen has gone, as when Decks is pressed right after One
    /// more, still has a buffer to report to; every screen shares the one handle.
    #[test]
    fn the_usage_handle_outlives_the_screen_that_took_it() {
        type Held = std::rc::Rc<std::cell::RefCell<Vec<Signal<SharedUsageBuffer>>>>;
        #[component]
        fn ScreenStandIn() -> Element {
            let usage = use_usage();
            let held: Held = use_context();
            use_hook(|| held.borrow_mut().push(usage));
            rsx! {}
        }
        #[component]
        fn Page() -> Element {
            let visit = dioxus::core::generation();
            rsx! {
                if visit != 1 {
                    ScreenStandIn {}
                }
            }
        }
        let held = Held::default();
        let mut dom = VirtualDom::new(Page)
            .with_root_context(std::rc::Rc::clone(&held))
            .with_root_context(SharedUsageBuffer::new(ClientPlatform::Web, APP_VERSION));
        dom.rebuild_in_place();
        for _ in 0..2 {
            dom.mark_dirty(ScopeId::APP);
            dom.render_immediate(&mut dioxus::core::NoOpMutations);
            dom.in_runtime(|| {
                assert!(held.borrow()[0].try_peek().is_ok(), "the first visit's");
            });
        }
        let handles = held.borrow();
        assert_eq!(handles.len(), 2, "two visits");
        assert!(handles[0] == handles[1], "one handle for the app");
    }

    #[test]
    fn every_failure_keeps_its_kind() {
        assert!(matches!(
            failure(&ClientError::NotFound("gone".to_owned())),
            Failure::Status(404, m) if m == "gone"
        ));
        let decode = serde_json::from_str::<u32>("\"x\"").unwrap_err();
        assert!(matches!(
            failure(&ClientError::from(decode)),
            Failure::Decode(_)
        ));
    }

    #[test]
    fn a_leaving_page_sends_only_under_a_token_that_still_holds() {
        let session = test_fixtures::session();
        let ends = session.access_token.expires_at;
        let before = ends - chrono::TimeDelta::seconds(1);
        assert!(usable(Some(session.clone()), before).is_some());
        assert!(
            usable(Some(session), ends).is_none(),
            "it would need a refresh"
        );
        assert!(usable(None, before).is_none(), "signed out");
    }
}
