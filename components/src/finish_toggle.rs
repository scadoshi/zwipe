//! A Printings sheet's finish toggles, Foil and Etched: icon buttons in its dock that take the lit
//! toggle's accent fill, their mark in the theme's star color, while on, and pop as they turn on
//! (`assets/badge-ease.js`), as Star and Flag do.

use dioxus::prelude::*;
use zwipe_core::domain::card::card_finish::CardFinish;

use crate::data_action;
use crate::icons::DockIcon;
use crate::printing_sheet::keep_enter_here;

/// Foil's icon: a solid card with a four-point sparkle cut out. Our own drawing, as Etched's is.
const FOIL_ICON: &str = "M7 2H17Q20 2 20 5V19Q20 22 17 22H7Q4 22 4 19V5Q4 2 7 2ZM12 6Q10.8 10.8 6 12Q10.8 13.2 12 18Q13.2 13.2 18 12Q13.2 10.8 12 6Z";

/// Etched's icon: a solid card with three diagonal etch lines cut out.
const ETCHED_ICON: &str = "M7 2H17Q20 2 20 5V19Q20 22 17 22H7Q4 22 4 19V5Q4 2 7 2ZM8.2 12.5 12.5 8.2Q13.1 7.6 12.5 7Q11.9 6.4 11.3 7L7 11.3Q6.4 11.9 7 12.5Q7.6 13.1 8.2 12.5ZM8.2 17 17 8.2Q17.6 7.6 17 7Q16.4 6.4 15.8 7L7 15.8Q6.4 16.4 7 17Q7.6 17.6 8.2 17ZM12.7 17 17 12.7Q17.6 12.1 17 11.5Q16.4 10.9 15.8 11.5L11.5 15.8Q10.9 16.4 11.5 17Q12.1 17.6 12.7 17Z";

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
    let (action, path) = match finish {
        CardFinish::Foil => (data_action::FOIL, FOIL_ICON),
        CardFinish::Etched => (data_action::ETCHED, ETCHED_ICON),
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
            DockIcon { path }
        }
    }
}
