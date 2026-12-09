//! Pieces of a loading skeleton that stand in for the screens' own
//! elements: a line of text and a row of chips. A line
//! of text is a ghost bar in the element that holds it; a control is its own
//! box as a `ghost-box`, pulsing with its content drawn invisible, so each
//! keeps the element's size and place.

pub use components::{GhostText, GhostWords};
use dioxus::prelude::*;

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
