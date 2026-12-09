//! The deck page's controls, bands and foot while the deck loads, in the loaded page's own
//! elements. Nothing in them works.

use components::{ChipGhostItem, ChipRowGhost};
use dioxus::prelude::*;
use zwipe_ui::deck_cards::stacks::{CardsView, VIEW_LABEL};
use zwipe_ui::screens::deck_cards::{BOARDS, GROUP_BY, SHOW};

use crate::inbound::chrome::ghost::GhostIconButton;

/// Ghost rows in each band, the Commander band's one then a full group.
const BAND_ROWS: [usize; 2] = [1, 5];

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
        ChipRowGhost { label: SHOW, chips: chars(&[12, 3], 1), trailing: rsx! { GhostIconButton {} } }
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

/// The bands: a group's fold with its card rows.
#[component]
pub fn DeckBandsGhost() -> Element {
    rsx! {
        for (i, rows) in BAND_ROWS.into_iter().enumerate() {
            components::DeckFoldGhost { key: "{i}", chars: 12, hint: false,
                div { class: "deck-band-rows",
                    for r in 0..rows {
                        div { key: "{r}", class: "skeleton-card-row skeleton-card-row-art",
                            div { class: "skeleton-bar skeleton-card-thumb" }
                            div { class: "skeleton-bar skeleton-card-bar-row" }
                        }
                    }
                }
            }
        }
    }
}

/// The wide page's foot: Data in the left column, the Danger zone beside it.
#[component]
pub fn DeckFootGhost() -> Element {
    rsx! {
        div { class: "web-column", components::DataGhost {} }
        components::DangerGhost {}
    }
}
