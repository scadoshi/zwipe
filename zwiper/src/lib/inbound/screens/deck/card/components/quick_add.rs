//! Quick-add search bar for the deck cards screen.
//!
//! Draws the deck cards model's Quick add: the typed query, and the results
//! popped out under it over the list, which holds still. The search itself (debounce, the
//! deck-aware request, the add, which closes the results) is
//! `zwipe_ui::screens::deck_cards`'.

use components::{CompactField, MatchButton, MatchNote, MatchPane, ResultChipsGhost};
use dioxus::prelude::*;
use zwipe_core::domain::card::Card;
use zwipe_ui::screens::deck_cards::{self, QuickAddResults};

/// Live card-name search that adds the picked card straight to the mainboard.
///
/// `results` is `None` while the dropdown is closed.
#[component]
pub fn QuickAdd(
    query: String,
    results: Option<QuickAddResults>,
    oninput: EventHandler<String>,
    onclear: EventHandler,
    onadd: EventHandler<Card>,
) -> Element {
    rsx! {
        div { class: "quick-add",
            // The label sits inline-left like the Group by, Boards and Show rows, plain muted
            // text in the shared `chip-row-label`; the empty box fills the rest.
            div { class: "chip-row",
                CompactField {
                    id: "quick-add",
                    label: deck_cards::QUICK_ADD,
                    value: query,
                    clear_label: "Clear the search",
                    on_clear: move |()| onclear(()),
                    // Scroll back to the top on focus so the bar and the
                    // results that open under it are in view.
                    on_focus: move |_| {
                        let _ = document::eval(
                            "const el = document.querySelector('.screen-content'); if (el) el.scrollTo({ top: 0, behavior: 'smooth' });",
                        );
                    },
                    on_input: oninput,
                }
            }

            // The results pop out under the bar, over the rows below. A match adds its card to the
            // mainboard.
            if let Some(results) = results {
                MatchPane {
                    match results {
                        QuickAddResults::Searching => rsx! {
                            ResultChipsGhost { class: "btn-action match-btn", status: deck_cards::SEARCHING }
                        },
                        QuickAddResults::Empty => rsx! {
                            MatchNote { "{deck_cards::NO_RESULTS}" }
                        },
                        QuickAddResults::InDeck(name) => rsx! {
                            MatchNote { {deck_cards::already_in_deck(&name)} }
                        },
                        QuickAddResults::Found(cards) => rsx! {
                            for (i, card) in cards.iter().cloned().enumerate() {
                                MatchButton {
                                    key: "{card.scryfall_data.id}",
                                    label: card.scryfall_data.name.clone(),
                                    index: i,
                                    on_pick: move |()| onadd(card.clone()),
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}
