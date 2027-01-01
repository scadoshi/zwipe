//! The Tune popup and the Workshop button that opens it.

use dioxus::prelude::*;
use orangui::{InfoButton, use_overlay_back_action};
use zwipe_core::http::contracts::tune::HttpTuneStatus;
use zwipe_ui::screens::tune_cuts::{self, Kind, Popup, Stopped, WantMore};

use crate::hint::ContentHintDialog;
use crate::icons::{self, DockIcon};
use crate::popout::{Align, Popout, use_popout};
use crate::tune::die::{Die, use_reset};

/// The `data-action` the Workshop button carries, which the popup grows out of.
pub const TUNE_ACTION: &str = "tune";

/// The crossed hammer and wrench, Material Design Icons' `hammer-wrench` (Apache 2.0,
/// `components/LICENSE-MDI`), for Workshop.
pub const HAMMER_WRENCH: &str = "M13.78 15.3L19.78 21.3L21.89 19.14L15.89 13.14L13.78 15.3ZM17.5 10.1C17.11 10.1 16.69 10.05 16.36 9.91L4.97 21.25L2.86 19.14L10.27 11.74L8.5 9.96L7.78 10.66L6.33 9.25V12.11L5.63 12.81L2.11 9.25L2.81 8.55H5.62L4.22 7.14L7.78 3.58C8.95 2.41 10.83 2.41 12 3.58L9.89 5.74L11.3 7.14L10.59 7.85L12.38 9.63L14.2 7.75C14.06 7.42 14 7 14 6.63C14 4.66 15.56 3.11 17.5 3.11C18.09 3.11 18.61 3.25 19.08 3.53L16.41 6.2L17.91 7.7L20.58 5.03C20.86 5.5 21 6 21 6.63C21 8.55 19.45 10.1 17.5 10.1Z";

/// The scissors icon for Cuts, Lucide's `scissors` as a filled shape (ISC,
/// `components/LICENSE-LUCIDE`).
pub const SCISSORS: &str = "M2 6C2 3.79 3.79 2 6 2C8.21 2 10 3.79 10 6C10 6.63 9.85 7.23 9.59 7.76Q9.61 7.77 9.62 7.78L12 10.16L19.08 3.08Q20 2.16 20.92 3.08Q21.38 3.54 21.38 4Q21.38 4.46 20.92 4.92L13.84 12L20.92 19.08Q21.84 20 20.92 20.92Q20 21.84 19.08 20.92L12 13.84L9.62 16.22Q9.61 16.23 9.59 16.24C9.85 16.77 10 17.37 10 18C10 20.21 8.21 22 6 22C3.79 22 2 20.21 2 18C2 15.79 3.79 14 6 14C6.63 14 7.23 14.15 7.76 14.41Q7.77 14.39 7.78 14.38L10.16 12L7.78 9.62Q7.77 9.61 7.76 9.59C7.23 9.85 6.63 10 6 10C3.79 10 2 8.21 2 6ZM4.5 6C4.5 6.83 5.17 7.5 6 7.5C6.83 7.5 7.5 6.83 7.5 6C7.5 5.17 6.83 4.5 6 4.5C5.17 4.5 4.5 5.17 4.5 6ZM4.5 18C4.5 18.83 5.17 19.5 6 19.5C6.83 19.5 7.5 18.83 7.5 18C7.5 17.17 6.83 16.5 6 16.5C5.17 16.5 4.5 17.17 4.5 18Z";

/// The icon before a kind's label, in the popup's rows and wherever else the kind is offered.
#[must_use]
pub fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Cuts => SCISSORS,
        Kind::Adds => icons::PLUS,
    }
}

/// The popup, as the popout shell runs it: it grows out of the Workshop button, lined up on
/// its right edge. The click-away layer and a choice close it.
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

/// The Workshop button in a dock, the hammer and wrench: it opens the [`TunePopup`] sharing
/// `open`, and is lit while it is.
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
            DockIcon { path: HAMMER_WRENCH }
        }
    }
}

/// The Tune popup, open while `open`, for an account that stands as `status` says: its title
/// with the `?` that says Tune is in beta, that AI is used and where the deck goes, and the Beta
/// chip; a button for each kind of run built so far ([`Kind::BUILT`]), its icon before its
/// label; and under them the die with the runs the day has left on its face.
///
/// When no run can start, the buttons are grayed and answer nothing, and the lines beside the
/// die say why: the account must verify its email (the die blank), the day's runs are used (the
/// die blank, when they come back on the device's own clock, and a Want more button that calls
/// `on_want_more` and then reads as noted for the day), Tune is paused for the month, or the AI
/// provider is down (the die faded, its number kept).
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
    fn the_workshop_button_draws_the_hammer_and_wrench_with_its_license_beside_it() {
        assert!(render(false).contains(HAMMER_WRENCH));
        let notice = include_str!("../../LICENSE-MDI");
        for part in ["HAMMER_WRENCH", "Pictogrammers", "Apache License"] {
            assert!(notice.contains(part), "{part} in the notice");
        }
    }

    #[test]
    fn the_workshop_button_is_lit_only_while_its_popup_is_open() {
        let shut = render(false);
        assert!(!shut.contains("action-dock-on"), "{shut}");
        assert!(shut.contains(r#"aria-expanded="false""#), "{shut}");
        let open = render(true);
        assert!(open.contains("action-dock-on"), "{open}");
        assert!(open.contains(r#"aria-expanded="true""#), "{open}");
    }
}
