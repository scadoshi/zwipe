//! The Tune popup and the wrench that opens it.

use dioxus::prelude::*;
use orangui::{InfoButton, use_overlay_back_action};
use zwipe_core::http::contracts::tune::HttpTuneStatus;
use zwipe_ui::screens::tune_cuts::{self, Kind, Popup, Stopped, WantMore};

use crate::hint::ContentHintDialog;
use crate::icons::{self, DockIcon};
use crate::popout::{Align, Popout, use_popout};
use crate::tune::die::{Die, use_reset};

/// The `data-action` the wrench carries, which the popup grows out of.
pub const TUNE_ACTION: &str = "tune";

/// The wrench icon, Lucide's `wrench` drawn as one path (ISC, `components/LICENSE-LUCIDE`).
pub const WRENCH: &str = "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z";

/// The scissors icon for Cuts, Lucide's `scissors` drawn as one path (ISC,
/// `components/LICENSE-LUCIDE`).
pub const SCISSORS: &str = "M6 3a3 3 0 1 0 0 6 3 3 0 1 0 0-6M8.12 8.12 12 12M20 4 8.12 15.88M6 15a3 3 0 1 0 0 6 3 3 0 1 0 0-6M14.8 14.8 20 20";

/// The circling-back arrow for Skips, Lucide's `rotate-ccw` drawn as one path (ISC,
/// `components/LICENSE-LUCIDE`).
pub const CIRCLE_BACK: &str = "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8M3 3v5h5";

/// The warning triangle for Problems, Lucide's `triangle-alert` drawn as one path (ISC,
/// `components/LICENSE-LUCIDE`).
pub const WARNING: &str =
    "M21.73 18l-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3M12 9v4M12 17h.01";

/// The icon before a kind's label, in the popup's rows and wherever else the kind is offered.
#[must_use]
pub fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Cuts => SCISSORS,
        Kind::Adds => icons::PLUS,
        Kind::Skips => CIRCLE_BACK,
        Kind::Problems => WARNING,
    }
}

/// The popup, as the popout shell runs it: it grows out of the wrench, lined up on its right
/// edge. The click-away layer and a choice close it.
const POPUP: Popout = Popout {
    id: "tune-popup",
    action: TUNE_ACTION,
    dock: "",
    body: ".tune-body",
    closers: ".tune-backdrop, .tune-list > button:not(:disabled)",
    align: Align::End,
    drop: false,
    focus: ".tune-list > button",
};

/// The wrench in a dock, which opens the [`TunePopup`] sharing `open`, and is lit while it is.
#[component]
pub fn TuneButton(open: Signal<bool>) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: if open() { "action-dock-btn action-dock-on" } else { "action-dock-btn" },
            "data-action": TUNE_ACTION,
            "aria-label": tune_cuts::TUNE,
            "aria-haspopup": "dialog",
            "aria-expanded": "{open()}",
            onclick: move |_| open.set(true),
            DockIcon { path: WRENCH }
        }
    }
}

/// The Tune popup, open while `open`, for an account that stands as `status` says: its title
/// with the `?` that says Tune is in beta, that AI is used and where the deck goes, and the Beta
/// chip; a button for each kind of run built so far ([`Kind::BUILT`]), its icon before its
/// label; and under them the die with the runs the day has left on its face.
///
/// When no run can start, the buttons are grayed and answer nothing, and the lines beside the
/// die say why: the day's runs are used (the die blank, when they come back on the device's own
/// clock, and a Want more button that calls `on_want_more` and then reads as noted for the
/// day), Tune is paused for the month, or the AI provider is down (the die faded, its number
/// kept).
///
/// It grows out of the [`TuneButton`] and runs back into it, and stays mounted while closed so
/// it can. `on_pick` is called with the kind as its button is pressed.
#[component]
pub fn TunePopup(
    open: Signal<bool>,
    status: HttpTuneStatus,
    on_pick: EventHandler<Kind>,
    on_want_more: EventHandler<()>,
) -> Element {
    let close = Callback::new(move |()| {
        let mut open = open;
        open.set(false);
    });
    let layer = use_overlay_back_action(open.into(), close);
    use_popout(POPUP, open.into(), "");
    let mut hint_open = use_signal(|| false);
    let mut asked = use_signal(|| false);
    let reset = use_reset();
    let z = layer().map(|z| format!("--overlay-z: {z};"));
    let reset = reset();
    let popup = Popup::new(&status, reset.as_ref(), asked());
    let stopped = popup.stopped.is_some();
    rsx! {
        div { class: if open() { "tune nav-dropdown-open" } else { "tune" }, style: z,
            if open() {
                div { class: "nav-dropdown-backdrop send-to-backdrop tune-backdrop", onclick: move |_| close.call(()) }
            }
            div {
                id: POPUP.id,
                class: "popout tune-popup",
                role: "dialog",
                "aria-label": tune_cuts::TUNE,
                "aria-hidden": if open() { "false" } else { "true" },
                div { class: "tune-body",
                    div { class: "tune-head",
                        h2 { class: "panel-title", {tune_cuts::TUNE} }
                        InfoButton { onclick: move |_| hint_open.set(true) }
                        span { class: "stat-chip stat-chip-warning", {tune_cuts::BETA} }
                    }
                    div { class: "tune-list",
                        for kind in Kind::BUILT.iter().copied() {
                            button {
                                key: "{kind:?}",
                                r#type: "button",
                                class: "btn tune-choice",
                                disabled: stopped,
                                onclick: move |_| {
                                    close.call(());
                                    on_pick.call(kind);
                                },
                                DockIcon { path: kind_icon(kind) }
                                {kind.label()}
                            }
                        }
                    }
                    div { class: "tune-foot", role: "group", "aria-label": popup.spoken(),
                        Die { runs: popup.runs, dimmed: stopped, seen: open() }
                        p { class: "tune-runs",
                            span { {popup.line} }
                            if let Some(sub) = &popup.sub {
                                span { "{sub}" }
                            } else if popup.stopped == Some(Stopped::NoRunsLeft) {
                                // Holds the line's room until the device has told the time.
                                span { "\u{a0}" }
                            }
                        }
                    }
                    if let Some(want) = popup.want_more {
                        button {
                            r#type: "button",
                            class: "btn tune-want",
                            disabled: want == WantMore::Noted,
                            onclick: move |_| {
                                asked.set(true);
                                on_want_more.call(());
                            },
                            match want {
                                WantMore::Offered => tune_cuts::WANT_MORE,
                                WantMore::Noted => tune_cuts::NOTED,
                            }
                        }
                    }
                }
            }
        }
        ContentHintDialog {
            open: hint_open,
            content: tune_cuts::tune_hint(status.runs_a_day(), reset.as_ref()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(open: bool) -> String {
        #[component]
        fn Host(open: bool) -> Element {
            let open = use_signal(|| open);
            rsx! {
                TuneButton { open }
            }
        }
        let mut dom = VirtualDom::new_with_props(Host, HostProps { open });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_wrench_is_lit_only_while_its_popup_is_open() {
        let shut = render(false);
        assert!(!shut.contains("action-dock-on"), "{shut}");
        assert!(shut.contains(r#"aria-expanded="false""#), "{shut}");
        let open = render(true);
        assert!(open.contains("action-dock-on"), "{open}");
        assert!(open.contains(r#"aria-expanded="true""#), "{open}");
    }
}
