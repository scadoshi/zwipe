//! One-time hint dialogs.
//!
//! Lightweight, contextual teaching moments: a dialog auto-opens the first
//! time a user reaches a screen (tracked per account via the `hints_shown`
//! map on the user), then never again. Screens may keep a small "?" button
//! that reopens it on demand. What a dialog says is zwipe-ui's
//! [`one_time`] copy, drawn by
//! [`OneTimeHintDialog`].

use components::hint::ContentHintDialog;
use dioxus::prelude::*;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::hint::one_time;

use crate::inbound::components::auth::ensure_session::EnsureFresh;
use crate::outbound::session::Persist;

/// The hint now open, if any, by its dialog's `open`. The app root provides it, and every
/// [`OneTimeHintDialog`] and every hint that opens itself notes itself here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenHint(pub Signal<Option<Signal<bool>>>);

impl OpenHint {
    /// Whether a hint other than `mine` is open. One whose screen has gone is not.
    fn other_than(self, mine: Signal<bool>) -> bool {
        self.0
            .peek()
            .is_some_and(|open| open != mine && open.try_peek().is_ok_and(|open| *open))
    }

    /// Notes that `open` is the hint now open.
    fn note(self, open: Signal<bool>) {
        let Self(mut slot) = self;
        if *slot.peek() != Some(open) {
            slot.set(Some(open));
        }
    }
}

/// Opens the returned signal once per account for the given hint key, and
/// reports the hint as shown so it never auto-opens again (on any device).
///
/// Fires at mount. For hints gated on async state (e.g. "the deck has
/// cards"), call [`open_and_record_hint`] from an effect instead, once the
/// gate first passes.
pub fn use_one_time_hint(key: &'static str) -> Signal<bool> {
    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let open = use_signal(|| false);

    use_hook(move || open_and_record_hint(key, session, client, open));

    open
}

/// Opens the dialog and records the hint as shown, unless this user has
/// already seen it or another hint is open: a dialog drawn over another leaves the first open
/// behind it, for Back to close unseen. That one isn't recorded, so it waits for the next visit.
/// The shared trigger behind [`use_one_time_hint`]; callers
/// with an async gate invoke it directly (guarded so it runs once).
///
/// Reporting is fire-and-forget: a failed report just means the hint may
/// auto-open once more later. The dialog itself opens optimistically.
pub fn open_and_record_hint(
    key: &'static str,
    mut session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    mut open: Signal<bool>,
) {
    let seen = session
        .peek()
        .as_ref()
        .is_none_or(|s| s.user.has_seen_hint(key));
    let up: Option<OpenHint> = try_consume_context();
    if seen || up.is_some_and(|up| up.other_than(open)) {
        return;
    }
    open.set(true);
    if let Some(up) = up {
        up.note(open);
    }
    spawn(async move {
        let Ok(s) = session.ensure_fresh(client).await else {
            return;
        };
        let http = client.peek().clone();
        match http.mark_hint_shown(key, &s).await {
            Ok(fresh_user) => {
                let current = session.peek().clone();
                if let Some(mut current) = current {
                    current.user = fresh_user;
                    // persist so the hint stays seen across app restarts
                    current.infallible_save();
                    session.set(Some(current));
                }
            }
            Err(e) => tracing::warn!("failed to record hint {key}: {e}"),
        }
    });
}

/// The dialog `hint` opens: its copy from [`one_time::content_for_user`], for the session's account, and its
/// guide link, when zwipe.net has one. Nothing for a hint whose copy is
/// built per overlay, like Swipe select.
#[component]
pub fn OneTimeHintDialog(open: Signal<bool>, hint: OneTimeHint) -> Element {
    // One its `?` opened counts as open too.
    let up: Option<OpenHint> = try_use_context();
    use_effect(move || {
        if let (true, Some(up)) = (open(), up) {
            up.note(open);
        }
    });
    // The session's account says whether its email is verified, which Home's welcome reads.
    let session: Signal<Option<Session>> = use_context();
    let verified = session
        .read()
        .as_ref()
        .is_some_and(|s| s.user.email_verified_at.is_some());
    let Some(content) = one_time::content_for_user(hint, verified) else {
        return rsx! {};
    };
    rsx! {
        ContentHintDialog { open, content, actions: components::hint::guide_for_one_time(hint) }
    }
}

#[cfg(test)]
mod tests {
    use components::{DialogHostView, OverlayBackStack};
    use reqwest::Url;

    use super::*;
    use crate::test_fixtures::session;

    /// Two screens' hints and the stack their dialogs sit on, reached from the test.
    #[derive(Clone, Copy)]
    struct Probe {
        first: Signal<bool>,
        second: Signal<bool>,
        stack: OverlayBackStack,
    }

    fn app() -> Element {
        let session = use_context_provider(|| Signal::new(Some(session())));
        let client = use_context_provider(|| {
            Signal::new(ZwipeClient::new(Url::parse("http://127.0.0.1:9").unwrap()))
        });
        let stack = components::use_overlay_back_stack();
        use_context_provider(|| stack);
        let dialogs = components::use_dialog_host();
        use_context_provider(|| dialogs);
        use_context_provider(|| OpenHint(Signal::new(None)));
        let first = use_signal(|| false);
        let second = use_signal(|| false);
        use_context_provider(|| Probe {
            first,
            second,
            stack,
        });
        let mut offer = use_signal(|| 0_u32);
        use_context_provider(|| Offer(offer));
        use_effect(move || {
            if offer() > 0 {
                open_and_record_hint(OneTimeHint::DeckCards.key(), session, client, second);
                offer.set(0);
            }
        });
        rsx! {
            OneTimeHintDialog { open: first, hint: OneTimeHint::FirstDeck }
            OneTimeHintDialog { open: second, hint: OneTimeHint::DeckCards }
            DialogHostView {}
        }
    }

    /// Bumped to offer the second hint, as a screen's reply does.
    #[derive(Clone, Copy)]
    struct Offer(Signal<u32>);

    fn settle(dom: &mut VirtualDom) {
        for _ in 0..8 {
            dom.process_events();
            dom.render_immediate_to_vec();
        }
    }

    #[tokio::test]
    async fn a_hint_never_opens_itself_over_one_already_open() {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let (probe, Offer(mut offer)) =
            dom.in_scope(ScopeId::APP, || (use_context::<Probe>(), consume_context()));
        let Probe {
            mut first,
            second,
            mut stack,
        } = probe;
        // Its `?` opens the first.
        dom.in_scope(ScopeId::APP, || first.set(true));
        settle(&mut dom);
        dom.in_scope(ScopeId::APP, || offer.set(1));
        settle(&mut dom);
        dom.in_scope(ScopeId::APP, || {
            assert!(!second(), "it waits for the next visit");
            assert!(stack.close_top(), "Back closes the one on screen");
        });
        settle(&mut dom);
        dom.in_scope(ScopeId::APP, || {
            assert!(!first(), "closed");
            assert_eq!(stack.depth(), 0, "the next Back is the screen's");
            offer.set(1);
        });
        settle(&mut dom);
        dom.in_scope(ScopeId::APP, || {
            assert!(second(), "with none open it opens");
            assert_eq!(stack.depth(), 1);
        });
    }
}
