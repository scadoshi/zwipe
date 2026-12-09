//! The deck page while the deck loads, in the loaded page's own elements:
//! on a wide window the head, the controls, the bands, the folded stats and
//! the foot; on the phone the Profile list, Budget, the shut sections and
//! the foot. Nothing in them works.

use dioxus::prelude::*;
use zwipe_ui::deck_cards::stacks::CardsView;

use crate::inbound::chrome::ghost::{GhostChipRow, GhostIconButton, GhostText};

/// Ghost rows in each band, the Commander band's one then a full group.
const BAND_ROWS: [usize; 2] = [1, 5];

/// The controls: Quick add, View with `view` selected, Group by, Boards, then
/// Show with the fold-all button.
#[component]
pub fn DeckControlsGhost(view: CardsView) -> Element {
    let view_selected = usize::from(view == CardsView::Stacks);
    rsx! {
        div { class: "chip-row",
            span { class: "stat-chip stat-chip-p1 chip-row-label ghost-box", GhostText { chars: 9 } }
            div {
                class: "input-clear-wrap quick-add-ghost",
                // An empty field ghosts empty; the space keeps a typed field's height.
                div {
                    class: "input input-compact input-placeholder",
                    style: "line-height: normal;",
                    "\u{a0}"
                }
            }
        }
        GhostChipRow { label: 4, chips: vec![4, 6], selected: view_selected, class: "deck-view-switch" }
        GhostChipRow { label: 8, chips: vec![4, 10, 5, 9], selected: 0 }
        GhostChipRow { label: 6, chips: vec![4, 5, 4], selected: 0 }
        GhostChipRow { label: 4, chips: vec![12, 3], selected: 1, trailing: rsx! { GhostIconButton {} } }
    }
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

/// The Data list: Import and Export, a button each.
#[component]
fn DataGhost() -> Element {
    rsx! {
        components::DeckActionsGhost { title: 4, rows: vec![(12, 6), (12, 6)] }
    }
}

/// The Danger zone list: Clear skips and Delete deck, a button each.
#[component]
fn DangerGhost() -> Element {
    rsx! {
        components::DeckActionsGhost { title: 11, rows: vec![(11, 5), (11, 6)] }
    }
}

/// The wide page's foot: Data in the left column, the Danger zone beside it.
#[component]
pub fn DeckFootGhost() -> Element {
    rsx! {
        div { class: "web-column", DataGhost {} }
        DangerGhost {}
    }
}
