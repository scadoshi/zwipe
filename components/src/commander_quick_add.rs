//! The Maybeboard's Quick add, the first control under its heading: a commander-name search
//! whose results pop out under it ([`MatchPane`]), each a button that adds its card.

use dioxus::prelude::*;
use zwipe_core::domain::card::Card;
use zwipe_ui::screens::commander_maybeboard::{
    NO_RESULTS, QUICK_ADD, QuickAddResults, SEARCHING,
};

use crate::{CompactField, MatchButton, MatchNote, MatchPane, ResultChipsGhost};

/// The Quick add row: its label, the field `id` holding `query` (each edit to `on_type`), then
/// `results` while a search runs. A result hands its card to `on_add`; the one at `lit` is lit,
/// and `on_key` takes the field's keys for a client that steps through them.
#[component]
pub fn CommanderQuickAdd(
    id: &'static str,
    query: String,
    on_type: EventHandler<String>,
    results: Option<QuickAddResults>,
    on_add: EventHandler<Card>,
    #[props(default)] lit: Option<usize>,
    #[props(default)] on_key: Option<EventHandler<KeyboardEvent>>,
) -> Element {
    rsx! {
        div { class: "quick-add",
            div { class: "chip-row",
                CompactField {
                    id,
                    label: QUICK_ADD,
                    class: "input input-compact match-field",
                    value: query,
                    clear_label: "Clear the search",
                    on_input: move |typed| on_type.call(typed),
                    on_clear: move |()| on_type.call(String::new()),
                    on_key,
                }
            }
            // The results pop out under the bar, over the rows below, which stay where they are.
            if let Some(results) = results {
                MatchPane {
                    match results {
                        QuickAddResults::Searching => rsx! {
                            ResultChipsGhost { class: "btn-action match-btn", status: SEARCHING }
                        },
                        QuickAddResults::Empty => rsx! {
                            MatchNote { {NO_RESULTS} }
                        },
                        QuickAddResults::Found(found) => rsx! {
                            for (i, card) in found.into_iter().enumerate() {
                                MatchButton {
                                    key: "{card.scryfall_data.id}",
                                    label: card.scryfall_data.name.clone(),
                                    lit: lit == Some(i),
                                    index: i,
                                    on_pick: move |()| on_add.call(card.clone()),
                                }
                            }
                        },
                    }
                }
            }
        }
    }
}

/// A Quick add row while its screen loads, the Commanders' or a deck's: its label and an empty
/// field as ghosts, in the loaded row's boxes so the field takes the loaded field's width.
#[component]
pub fn QuickAddGhost() -> Element {
    rsx! {
        div { class: "quick-add",
            div { class: "chip-row",
                span { class: "chip-row-label ghost-box", {QUICK_ADD} }
                // An empty field ghosts empty; the space keeps a typed field's height. The hidden
                // clear holds the room the loaded field keeps for its ×.
                div { class: "input-clear-wrap quick-add-ghost",
                    div { class: "input input-compact ghost-box", style: "line-height: normal;", "\u{a0}" }
                    span { class: "input-clear-btn", "aria-hidden": "true" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(results: Option<QuickAddResults>, lit: Option<usize>) -> String {
        #[component]
        fn Host(results: Option<QuickAddResults>, lit: Option<usize>) -> Element {
            rsx! {
                CommanderQuickAdd { id: "qa", query: "kre", on_type: |_| {}, results, on_add: |_| {}, lit }
            }
        }
        let mut dom = VirtualDom::new_with_props(Host, HostProps { results, lit });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn card(name: &str) -> Card {
        let json = include_str!("../../zwipe-ui/src/test_support/card.json");
        let mut card: Card = serde_json::from_str(json).expect("the fixture card parses");
        card.scryfall_data.name = name.to_owned();
        card
    }

    #[test]
    fn a_short_query_draws_no_results_and_the_notes_are_no_buttons() {
        assert!(!render(None, None).contains("match-pane"));
        let empty = render(Some(QuickAddResults::Empty), None);
        assert!(
            empty.contains(&format!("match-note\">{NO_RESULTS}<")),
            "{empty}"
        );
        let searching = render(Some(QuickAddResults::Searching), None);
        assert!(
            searching.contains("match-btn ghost-box") && !searching.contains("match-note"),
            "a search ghosts its chips, with no word showing: {searching}"
        );
        for html in [empty, searching] {
            assert_eq!(
                html.matches("<button").count(),
                1,
                "the field's clear only: {html}"
            );
        }
    }

    #[test]
    fn each_found_commander_is_a_button_and_the_lit_one_is_highlighted() {
        let found = QuickAddResults::Found(vec![card("Krenko"), card("Krark")]);
        let html = render(Some(found), Some(1));
        let krenko = html.find(">Krenko<").unwrap_or(usize::MAX);
        let lit = html.find("match-btn lit").unwrap_or(usize::MAX);
        let krark = html.find(">Krark<").unwrap_or(usize::MAX);
        assert!(krenko < lit && lit < krark && krark < usize::MAX, "{html}");
        assert_eq!(html.matches("match-btn lit").count(), 1, "{html}");
    }
}
