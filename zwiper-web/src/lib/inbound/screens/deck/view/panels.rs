//! The section at the foot of the deck view: Data opens Import (the owner's) and Export.

use components::DeckActions;
use dioxus::prelude::*;
use zwipe_ui::screens::deck_view::{DATA, MoreItem};

/// Data: Import where the owner's `on_import` is given, and Export (`on_export`) once the deck
/// has a card, each opening its drawer. A shared deck offers Export alone.
#[component]
pub fn DataPanel(
    on_import: Option<Callback<()>>,
    on_export: Callback<()>,
    has_cards: bool,
) -> Element {
    let mut items = Vec::new();
    if on_import.is_some() {
        items.push((MoreItem::ImportCards, true));
    }
    items.push((MoreItem::ExportCards, has_cards));
    rsx! {
        DeckActions {
            title: DATA,
            items,
            settle_key: "data",
            on_pick: move |item| match (item, on_import) {
                (MoreItem::ImportCards, Some(import)) => import.call(()),
                _ => on_export.call(()),
            },
        }
    }
}
