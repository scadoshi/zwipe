//! The deck page's Profile rows and its Warnings with their fixes.

use components::{
    DeckUnpricedRow, DeckWarningFix, DeckWarningRow, EntryEase, WarningRowKind, use_entries,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::DeckWarning;
use zwipe_ui::deck::warning::{self, Fix};
use zwipe_ui::screens::deck_view;

use crate::inbound::router::Route;

/// What a warning's fix buttons do, handed in by the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarningFixes {
    /// Sets a card's quantity.
    pub fix_quantity: Callback<(Uuid, i32)>,
    /// Clears the commander.
    pub clear_commander: Callback<()>,
    /// Takes a card out of the deck.
    pub remove: Callback<Uuid>,
}

/// The owner's deck and its warnings' fixes; a shared deck has none, and its
/// warnings read only.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarningActions {
    /// The deck the fixes change.
    pub deck_id: Uuid,
    /// What the fix buttons do.
    pub fixes: WarningFixes,
    /// Opens Import, a deck below its minimum's second fix.
    pub on_import: Callback<()>,
}

/// Warnings' Unpriced entry: the deck's cards with no price in the shown currency, and what a
/// tap on one of them does (its details open, to pick a priced printing).
#[derive(Debug, Clone, PartialEq)]
pub struct UnpricedEntry {
    /// The cards, from [`zwipe_ui::deck::warning::unpriced`].
    pub cards: Vec<Card>,
    /// The currency they have no price in.
    pub currency: PriceCurrency,
    /// Opens a card's details by its printing ID.
    pub open: Callback<Uuid>,
}

/// How many entries Warnings holds: the warnings, and the Unpriced entry while it has a card.
#[must_use]
pub fn warnings_count(warnings: &[DeckWarning], unpriced: Option<&UnpricedEntry>) -> usize {
    let unpriced = unpriced.is_some_and(|u| !u.cards.is_empty());
    warnings.len().saturating_add(usize::from(unpriced))
}

/// The key of Warnings' Unpriced entry among its entries.
const UNPRICED_KEY: &str = "unpriced";

/// The key of the line Warnings keeps once the last warning is fixed.
const NONE_LEFT_KEY: &str = "none-left";

/// One entry of Warnings' body.
#[derive(Debug, Clone, PartialEq)]
enum WarningItem {
    /// The deck's cards with no price in the shown currency.
    Unpriced(UnpricedEntry),
    /// The line left once a fix clears the last warning.
    NoneLeft,
    /// A warning, with its fixes where the owner's are given.
    Warning(DeckWarning),
}

/// Warnings' body: the Unpriced entry first while the deck has an unpriced card, then each
/// warning's message and, on the right, its fix where the owner's `actions` are given. Once a fix
/// has cleared the last one it says so, so the panel stays where it was. Entries grow in and
/// shrink out, so what sits under Warnings slides to its place.
#[component]
pub fn WarningsBody(
    warnings: Vec<DeckWarning>,
    actions: Option<WarningActions>,
    #[props(default)] unpriced: Option<UnpricedEntry>,
) -> Element {
    let navigator = use_navigator();
    let unpriced = unpriced.filter(|u| !u.cards.is_empty());
    let none_left = warnings.is_empty() && unpriced.is_none();
    let mut items: Vec<(String, WarningItem)> = Vec::new();
    if let Some(entry) = unpriced {
        items.push((UNPRICED_KEY.to_owned(), WarningItem::Unpriced(entry)));
    }
    if none_left {
        items.push((NONE_LEFT_KEY.to_owned(), WarningItem::NoneLeft));
    }
    items.extend(
        components::keyed_by_text(warnings)
            .into_iter()
            .map(|(key, warning)| (key, WarningItem::Warning(warning))),
    );
    let entries = use_entries(items);
    rsx! {
        div { class: "deck-warnings",
            for entry in entries {
                EntryEase { key: "{entry.key}", phase: entry.phase,
                    match entry.item {
                        WarningItem::Unpriced(UnpricedEntry { cards, currency, open }) => rsx! {
                            DeckUnpricedRow { cards, currency, on_open: open }
                        },
                        WarningItem::NoneLeft => rsx! {
                            DeckWarningRow { kind: WarningRowKind::NoneLeft, text: deck_view::NO_WARNINGS_LEFT }
                        },
                        WarningItem::Warning(item) => rsx! {
                            DeckWarningRow { kind: WarningRowKind::Warning, text: item.to_string(),
                                if let (Some(fix), Some(WarningActions { deck_id, fixes, on_import })) = (warning::fix(&item), actions) {
                                    span { class: "deck-warning-fixes",
                                        for (j, label) in warning::labels(fix).into_iter().enumerate() {
                                            DeckWarningFix {
                                                key: "{j}",
                                                fix,
                                                label,
                                                onclick: move |_| match fix {
                                                    Fix::BelowMinimum if j == 0 => {
                                                        navigator.push(Route::AddDeckCard { deck_id });
                                                    }
                                                    Fix::BelowMinimum => on_import.call(()),
                                                    Fix::Quantity { card, quantity } => fixes.fix_quantity.call((card, quantity)),
                                                    Fix::ClearCommander => fixes.clear_commander.call(()),
                                                    Fix::Remove { card } => fixes.remove.call(card),
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}
