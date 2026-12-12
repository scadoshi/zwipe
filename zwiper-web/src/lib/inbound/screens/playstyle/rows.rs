//! Playstyle's card rows: a suggestion with the reasons it fits, and the
//! Staples panel with its Type and Color filters.

use components::hint::HintButton;
use components::{PlainSection, StapleColorChips, StapleDecksChip, StapleTypeChips};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_type::CardType;
use zwipe_core::http::contracts::suggestions::{HttpCommanderSuggestion, HttpStaple};
use zwipe_ui::hint::HintTopic;
use zwipe_ui::playstyle::{
    StapleColor, StapleDeck, matching_staples, named_staple_decks, staple_colors_present,
    staple_decks, staple_identity, staple_percent, staple_type_line, staple_types_present,
};

use crate::inbound::cards::card_row::CardRow;
use crate::inbound::router::Route;

/// One suggestion: the card row with its reasons in the footer and
/// `Create deck`, then `Maybeboard` and `Remove` when the card has an oracle
/// id.
#[component]
pub fn SuggestionRow(
    suggestion: HttpCommanderSuggestion,
    deck_count: u32,
    expanded_card: Signal<Option<Uuid>>,
    on_start: EventHandler<Card>,
    on_maybe: EventHandler<Uuid>,
    on_dismiss: EventHandler<Uuid>,
) -> Element {
    let card = suggestion.card;
    let actions = suggestion_actions(card.clone(), on_start, on_maybe, on_dismiss);
    rsx! {
        CardRow {
            card,
            qty: 1,
            expanded_card,
            footer: rsx! {
                components::SuggestionReasons { reasons: suggestion.reasons, deck_count, popular: true }
            },
            extra_actions: actions,
        }
    }
}

/// A suggestion's actions: `Create deck`, then `Maybeboard` and `Remove`
/// when the card has an oracle id.
fn suggestion_actions(
    card: Card,
    on_start: EventHandler<Card>,
    on_maybe: EventHandler<Uuid>,
    on_dismiss: EventHandler<Uuid>,
) -> Element {
    let oracle_id = card.scryfall_data.oracle_id;
    rsx! {
        button {
            class: "card-action-btn",
            onclick: move |evt| {
                evt.stop_propagation();
                on_start.call(card.clone());
            },
            "Create deck"
        }
        if let Some(oid) = oracle_id {
            button {
                class: "card-action-btn",
                onclick: move |evt| {
                    evt.stop_propagation();
                    on_maybe.call(oid);
                },
                "Maybeboard"
            }
            button {
                class: "card-action-btn",
                onclick: move |evt| {
                    evt.stop_propagation();
                    on_dismiss.call(oid);
                },
                "Remove"
            }
        }
    }
}

/// The cards in the most of the user's decks, under their own Type and
/// Color rows; the first ten that match both show. The rows sit above the
/// panel at every width. The filters start over when the screen mounts again.
#[component]
pub fn StaplesPanel(
    staples: Vec<HttpStaple>,
    deck_count: u32,
    /// The user's decks, which name each staple's deck chips.
    decks: Vec<StapleDeck>,
    expanded_card: Signal<Option<Uuid>>,
) -> Element {
    let mut active_type: Signal<Option<CardType>> = use_signal(|| None);
    let mut active_color: Signal<Option<StapleColor>> = use_signal(|| None);
    let types = staple_types_present(&staples, staple_type_line);
    let colors = staple_colors_present(&staples, staple_identity);
    let rows = matching_staples(
        &staples,
        staple_type_line,
        staple_identity,
        active_type(),
        active_color(),
    );
    let filters = rsx! {
        StapleTypeChips { picked: active_type(), types, on_pick: move |t| active_type.set(t) }
        StapleColorChips { picked: active_color(), colors, on_pick: move |c| active_color.set(c) }
    };
    rsx! {
        div { class: "web-playstyle-cell web-playstyle-staples", "data-cursor-list": "",
            PlainSection {
                title: zwipe_ui::screens::playstyle::STAPLES_TITLE,
                class: "row-enter maybeboard-list",
                hint: rsx! {
                    HintButton { topic: HintTopic::SuggestionStaples }
                },
                {filters}
                if rows.is_empty() {
                    div { class: "activity-total activity-total-group",
                        span { class: "chip-note", "No staples match" }
                    }
                }
                for staple in rows {
                    StapleRow {
                        key: "{staple.card.scryfall_data.id}",
                        in_decks: named_staple_decks(&staple.deck_ids, &decks),
                        staple,
                        deck_count,
                        expanded_card,
                    }
                }
            }
        }
    }
}

/// A staple: its share of the user's decks in place of the quantity, and
/// how many decks run it in the footer, a chip that lists `in_decks`, each
/// opening its deck.
#[component]
fn StapleRow(
    staple: HttpStaple,
    deck_count: u32,
    in_decks: Vec<StapleDeck>,
    expanded_card: Signal<Option<Uuid>>,
) -> Element {
    let footer = staple_footer(&staple, deck_count, in_decks);
    rsx! {
        CardRow {
            card: staple.card,
            qty: i32::try_from(staple.decks).unwrap_or(i32::MAX),
            qty_tags: staple_percent(staple.decks, deck_count).into_iter().collect::<Vec<String>>(),
            expanded_card,
            footer,
        }
    }
}

/// How many of the user's decks run `staple`, as a chip that lists `in_decks`,
/// each opening its deck.
fn staple_footer(staple: &HttpStaple, deck_count: u32, in_decks: Vec<StapleDeck>) -> Element {
    let decks_label = staple_decks(staple.decks, deck_count);
    rsx! {
        StapleDecksChip {
            label: decks_label,
            decks: in_decks,
            on_open: move |deck_id: Uuid| {
                navigator().push(Route::ViewDeck { deck_id, view: None });
            },
        }
    }
}
