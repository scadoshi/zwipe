//! The deck page's way into Tune: the Workshop button in its docks and the popup it opens.
//!
//! The deck page asks the server once how Tune stands and shares the answer, so the Profile's
//! dock and the Cards' dock each draw a Workshop button that opens the page's one popup.

use components::tune::{TuneButton, TunePopup};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::http::contracts::tune::HttpTuneStatus;
use zwipe_ui::screens::tune_cuts::Kind;

use crate::inbound::components::auth::authed::Authed;
use crate::inbound::router::Router;

/// How Tune stands for the deck page's docks, shared from the page by context.
#[derive(Clone, Copy)]
pub(crate) struct TuneDock {
    /// Whether the popup is open.
    open: Signal<bool>,
    /// The server's word on Tune, `None` until it answers or when it can't be read.
    status: Signal<Option<HttpTuneStatus>>,
    /// Tells the server the player asked for more runs today.
    want_more: Callback<()>,
}

/// The status a Workshop button shows for: none until the server says Tune is on.
fn shown(status: Option<HttpTuneStatus>) -> Option<HttpTuneStatus> {
    status.filter(|status| status.enabled)
}

/// Asks the server how Tune stands, once per mount, and shares the answer with the page's
/// [`TuneDockButton`]es and its [`TuneDockPopup`]. A failed ask leaves no button and says nothing.
pub(crate) fn use_tune_dock(authed: Authed) -> TuneDock {
    let open = use_signal(|| false);
    let mut status = use_signal(|| None);
    use_hook(move || {
        spawn(async move {
            let answer = authed
                .try_run_quiet("tune_status", |c, s| async move { c.tune_status(&s).await })
                .await;
            status.set(answer.ok());
        });
    });
    // The button reads as noted at once; a press the server never heard of is offered again on
    // the next visit.
    let want_more = use_callback(move |()| {
        spawn(async move {
            let asked = authed
                .try_run_quiet("tune_want_more", |c, s| async move {
                    c.want_more_tune_runs(&s).await
                })
                .await;
            drop(asked);
        });
    });
    use_context_provider(|| TuneDock {
        open,
        status,
        want_more,
    })
}

/// The Workshop button in a deck dock. Draws nothing until the server says Tune is on, or outside a deck
/// page.
#[component]
pub(crate) fn TuneDockButton() -> Element {
    let Some(dock) = try_use_context::<TuneDock>() else {
        return rsx! {};
    };
    rsx! {
        if shown((dock.status)()).is_some() {
            TuneButton { open: dock.open }
        }
    }
}

/// The deck page's Tune popup, which grows out of whichever [`TuneDockButton`] was pressed. Cuts
/// opens the Cuts screen for `deck_id` and Adds opens the Adds screen.
#[component]
pub(crate) fn TuneDockPopup(deck_id: Uuid) -> Element {
    let dock: TuneDock = use_context();
    let navigator = use_navigator();
    rsx! {
        if let Some(status) = shown((dock.status)()) {
            TunePopup {
                open: dock.open,
                status,
                on_pick: move |kind| match kind {
                    Kind::Cuts => {
                        navigator.push(Router::TuneCuts { deck_id });
                    }
                    Kind::Adds => {
                        navigator.push(Router::TuneAdds { deck_id });
                    }
                },
                on_want_more: move |()| dock.want_more.call(()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use components::tune::TUNE_ACTION;

    use super::*;

    const ON: HttpTuneStatus = HttpTuneStatus {
        enabled: true,
        runs_left: 2,
        paused: false,
        down: false,
        runs_used: 0,
        wanted_more: false,
        needs_verified_email: false,
    };

    /// A dock holding a Workshop button, on a page whose Tune stands as `status`.
    fn dock_html(status: Option<HttpTuneStatus>) -> String {
        #[component]
        fn Page(status: Option<HttpTuneStatus>) -> Element {
            let open = use_signal(|| false);
            let status = use_signal(|| status);
            let want_more = use_callback(|()| {});
            use_context_provider(|| TuneDock {
                open,
                status,
                want_more,
            });
            rsx! {
                TuneDockButton {}
            }
        }
        let mut dom = VirtualDom::new_with_props(Page, PageProps { status });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_workshop_button_shows_only_once_the_server_says_tune_is_on() {
        let button = format!(r#"data-action="{TUNE_ACTION}""#);
        assert!(dock_html(Some(ON)).contains(&button));
        // Runs left and a pause don't hide it: the popup says so.
        let spent = HttpTuneStatus {
            runs_left: 0,
            paused: true,
            ..ON
        };
        assert!(dock_html(Some(spent)).contains(&button));
        let off = HttpTuneStatus {
            enabled: false,
            ..ON
        };
        assert_eq!(dock_html(Some(off)), "", "Tune off");
        assert_eq!(dock_html(None), "", "no answer yet");
    }

    #[test]
    fn cuts_and_adds_each_open_their_own_screen() {
        let source = include_str!("tune.rs");
        let (screen, _) = source.split_once("#[cfg(test)]").unwrap();
        let (_, picks) = screen
            .split_once("on_pick: move |kind| match kind {")
            .unwrap();
        let (cuts, rest) = picks.split_once("Kind::Adds => {").unwrap();
        let (adds, rest) = rest.split_once("on_want_more").unwrap();
        assert!(cuts.contains("Kind::Cuts => {"), "{cuts}");
        assert!(
            cuts.contains("navigator.push(Router::TuneCuts { deck_id });"),
            "{cuts}"
        );
        assert!(
            adds.contains("navigator.push(Router::TuneAdds { deck_id });"),
            "{adds}"
        );
        assert!(
            !adds.contains("Kind::") && !rest.contains("Kind::"),
            "two kinds, two arms: {adds}"
        );
    }

    #[test]
    fn a_dock_outside_a_deck_page_has_no_workshop_button() {
        let mut dom = VirtualDom::new(|| rsx! { TuneDockButton {} });
        dom.rebuild_in_place();
        assert_eq!(dioxus_ssr::render(&dom), "");
    }
}
