//! The Tune popup and the wrench that opens it.

use dioxus::prelude::*;
use orangui::{InfoButton, use_overlay_back_action};
use zwipe_ui::screens::tune_cuts;

use crate::hint::ContentHintDialog;
use crate::icons::DockIcon;
use crate::popout::{Align, Popout, use_popout};

/// The `data-action` the wrench carries, which the popup grows out of.
pub const TUNE_ACTION: &str = "tune";

/// The wrench icon, Lucide's `wrench` drawn as one path (ISC, `components/LICENSE-LUCIDE`).
pub const WRENCH: &str = "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z";

/// The popup, as the popout shell runs it: it grows out of the wrench, lined up on its right
/// edge. The click-away layer and a choice close it.
const POPUP: Popout = Popout {
    id: "tune-popup",
    action: TUNE_ACTION,
    dock: "",
    body: ".tune-body",
    closers: ".tune-backdrop, .tune-list > button",
    align: Align::End,
    drop: false,
    focus: ".tune-list > button",
};

/// The wrench in a dock, which opens the [`TunePopup`] sharing `open`.
#[component]
pub fn TuneButton(open: Signal<bool>) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: "action-dock-btn",
            "data-action": TUNE_ACTION,
            "aria-label": tune_cuts::TUNE,
            "aria-haspopup": "dialog",
            onclick: move |_| open.set(true),
            DockIcon { path: WRENCH }
        }
    }
}

/// The Tune popup, open while `open`: its title with the `?` that says AI is used and where the
/// deck goes, a button per kind of run, and under them how many runs the day has left, or that
/// Tune is paused. It grows out of the [`TuneButton`] and runs back into it, and stays mounted
/// while closed so it can. `on_cuts` is called as Cuts is pressed.
#[component]
pub fn TunePopup(
    open: Signal<bool>,
    runs_left: u32,
    paused: bool,
    on_cuts: EventHandler<()>,
) -> Element {
    let close = Callback::new(move |()| {
        let mut open = open;
        open.set(false);
    });
    let layer = use_overlay_back_action(open.into(), close);
    use_popout(POPUP, open.into(), "");
    let mut hint_open = use_signal(|| false);
    let z = layer().map(|z| format!("--overlay-z: {z};"));
    let foot = if paused {
        tune_cuts::PAUSED.to_owned()
    } else {
        tune_cuts::runs_left(runs_left)
    };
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
                    }
                    div { class: "tune-list",
                        button {
                            r#type: "button",
                            class: "btn tune-choice",
                            onclick: move |_| {
                                close.call(());
                                on_cuts.call(());
                            },
                            {tune_cuts::TITLE}
                        }
                    }
                    p { class: "tune-runs", "{foot}" }
                }
            }
        }
        ContentHintDialog { open: hint_open, content: tune_cuts::tune_hint() }
    }
}
