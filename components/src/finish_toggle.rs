//! A Printings sheet's finish toggles, Foil and Etched: icon buttons in its dock that take the lit
//! toggle's accent fill, their mark in the theme's star color, while on, and pop as they turn on
//! (`assets/badge-ease.js`), as Star and Flag do.

use dioxus::prelude::*;
use zwipe_core::domain::card::card_finish::CardFinish;

use crate::data_action;
use crate::printing_sheet::keep_enter_here;

/// A card's outline, the frame both finish icons draw their mark on. Our own drawing, at the
/// dock icons' stroke.
const CARD_OUTLINE: &str =
    "M7 3h10a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z";

/// Foil's mark: a four-point sparkle in the card, filled while on.
const FOIL_MARK: &str =
    "M12 7.5Q12.7 11.3 16.5 12Q12.7 12.7 12 16.5Q11.3 12.7 7.5 12Q11.3 11.3 12 7.5z";

/// Etched's mark: three diagonal etch lines across the card.
const ETCHED_MARK: &str = "M8.5 12.5l4-4M8.5 16.5l7-7M11.5 17.5l4-4";

/// The toggle for `finish`, named for it and pressed while `on`; a press hands `next` to
/// `on_choose`. A `disabled` one holds its place for a printing not sold in it. Draws nothing for
/// the nonfoil, which is both toggles off.
#[component]
pub(crate) fn FinishToggle(
    finish: CardFinish,
    on: bool,
    next: CardFinish,
    on_choose: Callback<CardFinish>,
    #[props(default)] disabled: bool,
) -> Element {
    let (action, mark) = match finish {
        CardFinish::Foil => (data_action::FOIL, FOIL_MARK),
        CardFinish::Etched => (data_action::ETCHED, ETCHED_MARK),
        CardFinish::Nonfoil => return rsx! {},
    };
    let label = finish.label();
    rsx! {
        button {
            r#type: "button",
            class: if on { "action-dock-btn printing-finish action-dock-on" } else { "action-dock-btn printing-finish" },
            "data-action": action,
            "aria-label": label,
            "aria-pressed": on,
            title: label,
            disabled,
            onclick: move |_| on_choose.call(next),
            onkeydown: keep_enter_here,
            svg {
                class: "action-dock-icon",
                view_box: "0 0 24 24",
                xmlns: "http://www.w3.org/2000/svg",
                "aria-hidden": "true",
                path { d: CARD_OUTLINE }
                path { class: "finish-mark", d: mark }
            }
        }
    }
}
