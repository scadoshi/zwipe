//! The deck page's controls and foot while the deck loads, in the loaded page's own
//! elements. Nothing in them works.

use components::{ChipGhostItem, ChipRowGhost};
use dioxus::prelude::*;
use zwipe_ui::deck_cards::stacks::{CardsView, VIEW_LABEL};
use zwipe_ui::screens::deck_cards::{BOARDS, GROUP_BY, SHOW};

/// The controls: Quick add, View with `view` selected, Group by, Boards, then
/// Show with the fold-all button.
#[component]
pub fn DeckControlsGhost(view: CardsView) -> Element {
    rsx! {
        components::QuickAddGhost {}
        ChipRowGhost {
            label: VIEW_LABEL,
            chips: [CardsView::List, CardsView::Stacks].map(|choice| ChipGhostItem::words(choice.label(), choice == view)).to_vec(),
            class: "deck-view-switch",
        }
        ChipRowGhost { label: GROUP_BY, chips: chars(&[4, 10, 5, 9], 0) }
        ChipRowGhost { label: BOARDS, chips: chars(&[4, 5, 4], 0) }
        ChipRowGhost { label: SHOW, chips: chars(&[12, 3], 1), trailing: rsx! { components::IconButtonGhost {} } }
    }
}

/// Chips `widths` characters wide, the one at `selected` picked.
fn chars(widths: &[u16], selected: usize) -> Vec<ChipGhostItem> {
    widths
        .iter()
        .enumerate()
        .map(|(i, &width)| ChipGhostItem::chars(width, i == selected))
        .collect()
}

/// The wide page's foot: Data in the left column, the Danger zone beside it.
#[component]
pub fn DeckFootGhost() -> Element {
    rsx! {
        div { class: "web-column", components::DataGhost {} }
        components::DangerGhost {}
    }
}
