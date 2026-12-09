//! Pieces of a loading skeleton that stand in for the screens' own
//! elements: a line of text, a chip, an icon button, a row of chips. A line
//! of text is a ghost bar in the element that holds it; a control is its own
//! box as a `ghost-box`, pulsing with its content drawn invisible, so each
//! keeps the element's size and place.

pub use components::{GhostText, GhostWords};
use dioxus::prelude::*;

/// The line height of a button, which a ghost of one takes itself, being no control.
const BUTTON_LINE: &str = "line-height: normal;";

/// A chip whose label is `chars` wide: the chip's own box, its label drawn
/// invisible, in the selected chip's color when `selected`. `button` sets the
/// line height of the kit's `Chip`, a button. It does nothing.
#[component]
pub fn GhostChip(
    chars: u16,
    #[props(default)] button: bool,
    #[props(default)] selected: bool,
) -> Element {
    rsx! {
        div {
            class: if selected { "chip selected ghost-box" } else { "chip ghost-box" },
            style: if button { BUTTON_LINE } else { "" },
            GhostText { chars }
        }
    }
}

/// An icon button, in the button's own box. It does nothing.
#[component]
pub fn GhostIconButton() -> Element {
    rsx! {
        span { class: "btn-action btn-icon ghost-box" }
    }
}

/// A chip row: its plain label `label` characters wide, then chips whose labels are `chips`
/// characters wide, the one at `selected` picked, in the shared row ghost.
#[component]
pub fn GhostChipRow(
    label: u16,
    chips: Vec<u16>,
    #[props(default)] selected: Option<usize>,
) -> Element {
    rsx! {
        components::ChipRowGhost {
            label: "0".repeat(usize::from(label)),
            chips: chips
                .into_iter()
                .enumerate()
                .map(|(i, chars)| components::ChipGhostItem::chars(chars, selected == Some(i)))
                .collect::<Vec<_>>(),
        }
    }
}
