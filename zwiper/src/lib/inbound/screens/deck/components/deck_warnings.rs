//! Deck warnings section with action buttons for card-specific warnings, and the Unpriced entry
//! whose cards open on the Cards.

use components::{
    DeckUnpricedRow, DeckWarningFix, DeckWarningRow, EntryEase, WarningRowKind, keyed_by_text,
    use_entries,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_warning::DeckWarning;
use zwipe_ui::deck::warning::{self, Fix};
use zwipe_ui::screens::deck_view::{self, Action};

/// The key of the Unpriced entry among the warnings.
const UNPRICED_KEY: &str = "unpriced";

/// The key of the line kept once the last warning is fixed.
const NONE_LEFT_KEY: &str = "none-left";

/// One entry of the warnings.
#[derive(Debug, Clone, PartialEq)]
enum WarningItem {
    /// The cards with no price in the shown currency.
    Unpriced(Vec<Card>),
    /// The line left once a fix clears the last warning.
    NoneLeft,
    /// A warning, with its fixes.
    Warning(DeckWarning),
}

/// The warnings, each growing in and shrinking out as it comes and goes, so the sections under
/// them slide to their place.
#[component]
pub(crate) fn DeckWarnings(
    warnings: Vec<DeckWarning>,
    /// The cards with no price in `currency`, the Unpriced entry's; it shows while there is one.
    unpriced: Vec<Card>,
    currency: PriceCurrency,
    /// Opens an unpriced card's details by its printing ID.
    on_open_unpriced: EventHandler<Uuid>,
    ondispatch: EventHandler<Action>,
) -> Element {
    let none_left = warnings.is_empty() && unpriced.is_empty();
    let mut items: Vec<(String, WarningItem)> = Vec::new();
    if !unpriced.is_empty() {
        items.push((UNPRICED_KEY.to_owned(), WarningItem::Unpriced(unpriced)));
    }
    // Once a fix clears the last warning the panel stays and says so.
    if none_left {
        items.push((NONE_LEFT_KEY.to_owned(), WarningItem::NoneLeft));
    }
    items.extend(
        keyed_by_text(warnings)
            .into_iter()
            .map(|(key, warning)| (key, WarningItem::Warning(warning))),
    );
    let entries = use_entries(items);
    rsx! {
        div { class: "deck-warnings",
            for entry in entries {
                EntryEase { key: "{entry.key}", phase: entry.phase,
                    match entry.item {
                        WarningItem::Unpriced(cards) => rsx! {
                            DeckUnpricedRow { cards, currency, on_open: on_open_unpriced }
                        },
                        WarningItem::NoneLeft => rsx! {
                            DeckWarningRow { kind: WarningRowKind::NoneLeft, text: deck_view::NO_WARNINGS_LEFT }
                        },
                        WarningItem::Warning(warning) => rsx! {
                            DeckWarningRow { kind: WarningRowKind::Warning, text: warning.to_string(),
                                if let Some(fix) = warning::fix(&warning) {
                                    // The below-minimum warning's two fixes sit together;
                                    // every other warning has one.
                                    if fix == Fix::BelowMinimum {
                                        span { class: "deck-warning-fixes",
                                            for (label, action) in deck_view::fix_buttons(&warning) {
                                                DeckWarningFix {
                                                    fix,
                                                    label,
                                                    onclick: move |_| ondispatch.call(action.clone()),
                                                }
                                            }
                                        }
                                    } else {
                                        for (label, action) in deck_view::fix_buttons(&warning) {
                                            DeckWarningFix {
                                                fix,
                                                label,
                                                onclick: move |_| ondispatch.call(action.clone()),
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
