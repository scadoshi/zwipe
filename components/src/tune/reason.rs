//! A cut's reason: the bubble over the card, its ghost, and the modal that grows out of it.

use dioxus::prelude::*;
use orangui::use_overlay_back_action;
use zwipe_ui::screens::tune_cuts;

use crate::popout::{Align, Popout, use_popout};

/// The `data-action` the bubble carries, which the modal grows out of.
pub const REASON_ACTION: &str = "cut-reason";

/// The modal, as the popout shell runs it: it grows out of the bubble, on its left edge. The
/// close button, the dim, Keep and Cut close it.
const MODAL: Popout = Popout {
    id: "reason-modal",
    action: REASON_ACTION,
    dock: "",
    body: ".reason-modal-body",
    closers: ".reason-backdrop, .reason-modal .sheet-close, .reason-modal-actions > button",
    align: Align::Start,
    drop: false,
    focus: ".reason-modal .sheet-close",
};

/// Marks the bubble as clipped when its reason runs past the lines it shows, which brings in its
/// More.
const CLIPPED_JS: &str = r"requestAnimationFrame(() => {
  const text = document.querySelector('.reason-bubble .reason-text');
  if (text) text.parentElement.classList.toggle('reason-clipped', text.scrollHeight > text.clientHeight + 1);
});";

/// The reason over the card: a filled box four lines tall that holds its place while the card
/// under it swipes. A longer reason is cut at the fourth line with a More at its end. A press
/// anywhere on it calls `onclick`, which opens the [`ReasonModal`]. `id` is the cut's card: a
/// new one fades its reason in.
#[component]
pub fn ReasonBubble(id: String, reason: String, onclick: EventHandler<()>) -> Element {
    use_effect(use_reactive!(|reason| {
        let _ = reason;
        document::eval(CLIPPED_JS);
    }));
    rsx! {
        button {
            r#type: "button",
            class: "reason-bubble",
            "data-action": REASON_ACTION,
            "aria-haspopup": "dialog",
            onclick: move |_| onclick.call(()),
            span { key: "{id}", class: "reason-text", "{reason}" }
            span { class: "reason-more", "aria-hidden": "true", {tune_cuts::MORE} }
        }
    }
}

/// The bubble while no cut is there: its box at the same height with four bars for its lines.
#[component]
pub fn ReasonGhost() -> Element {
    rsx! {
        div { class: "reason-bubble reason-ghost", "aria-hidden": "true",
            for line in 0..4 {
                span { key: "{line}", class: "skeleton-bar reason-ghost-line" }
            }
        }
    }
}

/// The full reason, open while `open`: it grows out of the [`ReasonBubble`] as one box over a
/// dimmed, blurred page and runs back into it. `title` is the card's name; `children` are the
/// charts the reason points at ([`crate::tune::ReasonCharts`]). Keep and Cut at the bottom call
/// `on_keep` and `on_cut` and close it. In a short window the middle scrolls and the title and
/// the buttons stay. It stays mounted while closed so it can run back in.
#[component]
pub fn ReasonModal(
    open: Signal<bool>,
    title: String,
    reason: String,
    on_keep: EventHandler<()>,
    on_cut: EventHandler<()>,
    children: Element,
) -> Element {
    let close = Callback::new(move |()| {
        let mut open = open;
        open.set(false);
    });
    let layer = use_overlay_back_action(open.into(), close);
    use_popout(MODAL, open.into(), "");
    let z = layer().map(|z| format!("--overlay-z: {z};"));
    rsx! {
        div { class: if open() { "reason nav-dropdown-open" } else { "reason" }, style: z,
            if open() {
                div { class: "alert-dialog-overlay reason-backdrop", "data-state": "open", onclick: move |_| close.call(()) }
            }
            div {
                id: MODAL.id,
                class: "popout reason-modal",
                role: "dialog",
                aria_modal: "true",
                "aria-labelledby": "reason-title",
                "aria-hidden": if open() { "false" } else { "true" },
                div { class: "reason-modal-body",
                    div { class: "reason-modal-head",
                        h2 { id: "reason-title", class: "panel-title", "{title}" }
                        button {
                            r#type: "button",
                            class: "sheet-close",
                            "aria-label": "Close",
                            onclick: move |_| close.call(()),
                            "\u{00d7}"
                        }
                    }
                    div { class: "reason-modal-middle scroll-fade-y",
                        p { class: "reason-full", "{reason}" }
                        {children}
                    }
                    div { class: "alert-dialog-actions reason-modal-actions",
                        button {
                            r#type: "button",
                            class: "alert-dialog-cancel",
                            onclick: move |_| {
                                close.call(());
                                on_keep.call(());
                            },
                            {tune_cuts::KEEP}
                        }
                        button {
                            r#type: "button",
                            class: "alert-dialog-cancel",
                            onclick: move |_| {
                                close.call(());
                                on_cut.call(());
                            },
                            {tune_cuts::CUT}
                        }
                    }
                }
            }
        }
    }
}
