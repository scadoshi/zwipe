//! Deck warnings section with action buttons for card-specific warnings, and the Unpriced entry
//! whose cards open on the Cards.

use components::{DeckUnpricedRow, DeckWarningFix, DeckWarningRow, WarningRowKind};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::deck::deck_warning::DeckWarning;
use zwipe_ui::deck::warning::{self, Fix};
use zwipe_ui::screens::deck_view::{self, Action};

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
    rsx! {
        div { style: "display:flex;flex-direction:column;",
            if !unpriced.is_empty() {
                DeckUnpricedRow { cards: unpriced, currency, on_open: on_open_unpriced }
            }
            // Once a fix clears the last warning the panel stays and says so.
            if none_left {
                DeckWarningRow { kind: WarningRowKind::NoneLeft, text: deck_view::NO_WARNINGS_LEFT }
            }
            for warning in warnings.iter() {
                DeckWarningRow { kind: WarningRowKind::Warning, text: warning.to_string(),
                    if let Some(fix) = warning::fix(warning) {
                        // The below-minimum warning's two fixes sit together;
                        // every other warning has one.
                        if fix == Fix::BelowMinimum {
                            span { class: "deck-warning-fixes",
                                for (label, action) in deck_view::fix_buttons(warning) {
                                    DeckWarningFix {
                                        fix,
                                        label,
                                        onclick: move |_| ondispatch.call(action.clone()),
                                    }
                                }
                            }
                        } else {
                            for (label, action) in deck_view::fix_buttons(warning) {
                                DeckWarningFix {
                                    fix,
                                    label,
                                    onclick: move |_| ondispatch.call(action.clone()),
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
