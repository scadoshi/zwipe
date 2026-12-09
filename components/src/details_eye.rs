//! The swipe surfaces' eye (card details) button. Below the breakpoint it opens the details sheet,
//! as in the app. On a wide window the details always sit beside the card, so the eye draws nothing
//! there and a press does nothing.

use dioxus::prelude::*;

use crate::icons::EyeIcon;
use crate::media::use_wide;

/// One surface's eye: the window's width and the surface's details sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetailsEye {
    wide: Signal<bool>,
    sheet: Signal<bool>,
}

impl DetailsEye {
    /// Toggles the details sheet below the breakpoint.
    pub fn press(self) {
        let Self { wide, mut sheet } = self;
        if !*wide.peek() {
            sheet.toggle();
        }
    }
}

/// The eye for a surface whose details sheet opens on `sheet`.
#[must_use]
pub fn use_details_eye(sheet: Signal<bool>) -> DetailsEye {
    DetailsEye {
        wide: use_wide(),
        sheet,
    }
}

/// The eye as a dock button below the breakpoint, disabled while there is no card.
#[component]
pub fn DockEye(eye: DetailsEye, disabled: bool) -> Element {
    if (eye.wide)() {
        return rsx! {};
    }
    rsx! {
        button {
            class: "action-dock-btn web-dock-eye",
            "aria-label": "Card details",
            disabled,
            onclick: move |_| eye.press(),
            EyeIcon {}
        }
    }
}
