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

use crate::inbound::components::navigation::matches_back::use_matches_back;

/// Live card-name search that adds the picked card straight to the mainboard.
///
/// `results` is `None` while the dropdown is closed. `named` is the deck's card the query names in full, said over the matches. `onclose` shuts the dropdown and keeps the text, for Back.
#[component]
pub fn QuickAdd(
    query: String,
    results: Option<QuickAddResults>,
    named: Option<String>,
    oninput: EventHandler<String>,
    onclear: EventHandler,
    onclose: Callback<()>,
    onadd: EventHandler<Card>,
) -> Element {
    use_matches_back(results.is_some(), onclose);
    rsx! {
        div { class: "quick-add",
            // The label sits inline-left like the Group by, Boards and Show rows, plain muted
            // text in the shared `chip-row-label`; the empty box fills the rest.
            div { class: "chip-row",
                CompactField {
                    id: "quick-add",
                    label: deck_cards::QUICK_ADD,
                    class: "input input-compact match-field",
                    value: query,
                    clear_label: "Clear the search",
                    on_clear: move |()| onclear(()),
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
                            if let Some(name) = named {
                                MatchNote { {deck_cards::already_in_deck(&name)} }
                            }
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
