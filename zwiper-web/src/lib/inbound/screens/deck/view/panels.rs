//! The two sections at the foot of the deck view: Data holds Import (the owner's) and Export,
//! Danger zone holds Clear skips and Delete, titled and buttoned in red.

use components::DeckActions;
use dioxus::prelude::*;
use zwipe_ui::screens::deck_view::{DANGER_ZONE, DATA, MoreItem};

use super::dialogs::DeckDialogs;
use crate::inbound::router::Route;

/// Data: Import where the owner's `import` route is given, and Export (to the `export` route)
/// once the deck has a card. A shared deck offers Export alone.
#[component]
pub fn DataPanel(import: Option<Route>, export: Route, has_cards: bool) -> Element {
    let navigator = use_navigator();
    let mut items = Vec::new();
    if import.is_some() {
        items.push((MoreItem::ImportCards, true));
    }
    items.push((MoreItem::ExportCards, has_cards));
    rsx! {
        DeckActions {
            title: DATA,
            items,
            settle_key: "data",
            on_pick: move |item| {
                let to = if item == MoreItem::ImportCards { import.clone() } else { Some(export.clone()) };
                if let Some(route) = to {
                    navigator.push(route);
                }
            },
        }
    }
}

/// Danger zone: Clear skips and Delete, each opening its dialog.
#[component]
pub fn DangerZonePanel(dialogs: DeckDialogs) -> Element {
    let DeckDialogs {
        mut clear,
        mut delete,
        ..
    } = dialogs;
    rsx! {
        DeckActions {
            title: DANGER_ZONE,
            danger: true,
            items: vec![(MoreItem::ClearSkips, true), (MoreItem::DeleteDeck, true)],
            settle_key: "danger",
            on_pick: move |item| {
                if item == MoreItem::DeleteDeck {
                    delete.set(true);
                } else {
                    clear.set(true);
                }
            },
        }
    }
}
