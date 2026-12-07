//! The Flip and Meld buttons a card image offers for a double-faced card or a meld half: under
//! the card wherever a [`FlippableCardImage`](crate::FlippableCardImage) draws them, and in the
//! deck page's featured cards' label row, which draws them itself.

use dioxus::prelude::*;

use crate::icons::{DockIcon, FLIP};
use crate::meld::MeldToggle;
use crate::{MELD, data_action};

/// Flip with classes `class`: turns a card with `total` faces from face `cur` to the next,
/// writing it to `face` and handing it to `on_face_change`. Its presses stop at the button, so a
/// flip never opens or swipes the card under it.
pub(crate) fn flip_button(
    class: &'static str,
    mut face: Signal<usize>,
    cur: usize,
    total: usize,
    on_face_change: Option<EventHandler<usize>>,
) -> Element {
    rsx! {
        button {
            r#type: "button",
            class,
            "aria-label": "Flip",
            title: "Flip",
            "data-action": data_action::FLIP,
            onclick: move |e| {
                e.stop_propagation();
                let next = cur.saturating_add(1).checked_rem(total).unwrap_or(0);
                face.set(next);
                if let Some(handler) = on_face_change {
                    handler.call(next);
                }
            },
            onpointerdown: move |e| e.stop_propagation(),
            onmousedown: move |e| e.stop_propagation(),
            ontouchstart: move |e| e.stop_propagation(),
            DockIcon { path: FLIP }
        }
    }
}

/// Meld for a meld half: shows the melded card in its place, wearing the accent while it does.
/// Its presses stop at the button, as Flip's do.
pub(crate) fn meld_button(meld: MeldToggle) -> Element {
    let on = meld.on();
    rsx! {
        button {
            r#type: "button",
            class: if on { "card-flip-button card-meld-button selected" } else { "card-flip-button card-meld-button" },
            "data-action": data_action::MELD,
            "aria-label": "Meld",
            title: "Meld",
            "aria-pressed": "{on}",
            onclick: move |e: MouseEvent| {
                e.stop_propagation();
                meld.toggle();
            },
            onpointerdown: move |e| e.stop_propagation(),
            onmousedown: move |e| e.stop_propagation(),
            ontouchstart: move |e| e.stop_propagation(),
            DockIcon { path: MELD }
        }
    }
}
