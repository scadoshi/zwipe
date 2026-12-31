//! The deck cards view's Quick add: type a name, pick a result, and the card
//! goes on the main deck.
//!
//! A search waits for a pause in typing and two characters, offers five
//! names, and surfaces skipped and removed cards too, since a typed name is
//! deliberate. The results sit under the box, pushing the rows below down.
//! ↑ and ↓ move through them and Enter adds the highlighted one, the first
//! unless the deck already has the card typed; a pick
//! clears the box, which closes them, and a refused add opens them again. Esc closes them and leaves the box, so the page's keys
//! answer again. `q` focuses the box; `/` opens the filter at its name.

use components::{
    CompactField, MatchButton, MatchNote, MatchPane, ResultChipsGhost, TOAST_QUICK,
    spawn_deck_write, use_mounted,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::colors::Colors;
use zwipe_core::domain::deck::{Board, DeckEntry};
use zwipe_core::http::contracts::card::UniversesBeyond;
use zwipe_core::http::contracts::deck_card::HttpCreateDeckCard;
use zwipe_ui::card::default_printing;
use zwipe_ui::deck_cards::closed_search::ClosedSearch;
use zwipe_ui::generation::Generation;
use zwipe_ui::screens::{add_cards, deck_cards};
use zwipe_ui::stores::undo::UndoAction;
use zwipe_ui::timing::{QUICK_ADD_DEBOUNCE, quick_add_searches};
use zwipe_ui::write_repeat::{self, WriteKey, Written};

use crate::inbound::card_stores::CardStores;
use crate::inbound::chrome::authed::use_authed;
use crate::inbound::telemetry;
use crate::outbound::timer;

/// The input's id, for `q`.
pub(crate) const QUICK_ADD_ID: &str = "quick-add";

/// Takes focus off the box.
const BLUR_JS: &str = "document.getElementById('__ID__')?.blur();";

/// The Quick add row. A picked card lands in `entries`, and `on_added` lets
/// the view run its pass again. Matches stay within `identity` when it holds
/// colors (the deck's commander identity), as Add's do.
#[component]
#[expect(
    clippy::wildcard_enum_match_arm,
    reason = "keyboard_types::Key is a foreign enum of every key; only the keys handled act"
)]
pub(crate) fn QuickAdd(
    deck_id: Uuid,
    mut entries: Signal<Vec<DeckEntry>>,
    identity: ReadSignal<Option<Colors>>,
    on_added: EventHandler<()>,
) -> Element {
    let authed = use_authed();
    let client: Signal<ZwipeClient> = use_context();
    let usage = telemetry::use_usage();
    let toast = use_toast();
    // An add lands even after the screen goes; what it then shows here waits on this.
    let mounted = use_mounted();
    let CardStores { mut undo, .. } = use_context();
    let mut query = use_signal(String::new);
    let mut results: Signal<Vec<Card>> = use_signal(Vec::new);
    let mut searching = use_signal(|| false);
    let mut show = use_signal(|| false);
    // The match the arrow keys reached, `None` before they move.
    let mut highlight = use_signal(|| None::<usize>);
    let mut searches = use_signal(Generation::default);
    // What the last pick closed, until its add lands or the box is typed in.
    let mut closed: Signal<Option<ClosedSearch>> = use_signal(|| None);
    // The next change to the text comes with its results, so it searches nothing.
    let mut reopened = use_signal(|| false);

    use_effect(move || {
        let q = query();
        let ticket = searches.write().next_ticket();
        highlight.set(None);
        if reopened.replace(false) {
            return;
        }
        let trimmed = q.trim().to_owned();
        if !quick_add_searches(&q) {
            show.set(false);
            return;
        }
        show.set(true);
        searching.set(true);
        spawn(async move {
            timer::sleep(QUICK_ADD_DEBOUNCE).await;
            if !searches.peek().is_current(ticket) {
                return;
            }
            let mut search = deck_cards::quick_add_query(&trimmed);
            if let Some(colors) = identity.peek().clone() {
                search.set_color_identity_within(colors);
            }
            let Ok(filter) = search.build() else {
                show.set(false);
                return;
            };
            usage.peek().record_search();
            let reply = authed
                .run_quiet("quick_add_search", |c, s| async move {
                    c.search_deck_cards(deck_id, &filter, UniversesBeyond::Show, &s)
                        .await
                })
                .await;
            if !searches.peek().is_current(ticket) {
                return;
            }
            searching.set(false);
            match reply {
                Some(page) => results.set(page.cards),
                None => show.set(false),
            }
        });
    });

    // A pick lands the card's cheapest regular printing, or the pick itself when its printings
    // fail to load or none qualifies.
    let mut add = move |picked: Card| {
        let picked_id = picked.scryfall_data.id;
        closed.set(Some(ClosedSearch::new(
            &picked,
            query.replace(String::new()),
            results.replace(Vec::new()),
        )));
        show.set(false);
        // A phone's keyboard drops with the focus, so the Added toast below it shows.
        document::eval(&BLUR_JS.replace("__ID__", QUICK_ADD_ID));
        let lane = picked.scryfall_data.oracle_id.unwrap_or(picked_id);
        spawn_deck_write(deck_id, lane, async move {
            let card = match picked.scryfall_data.oracle_id {
                Some(oracle_id) => {
                    let http = client.peek().clone();
                    match http.fetch_printings(oracle_id).await {
                        Ok(printings) => default_printing::cheapest_regular(&printings)
                            .cloned()
                            .unwrap_or(picked),
                        Err(e) => {
                            tracing::warn!("quick add printings failed: {e}");
                            picked
                        }
                    }
                }
                None => picked,
            };
            let id = card.scryfall_data.id;
            let request = HttpCreateDeckCard::new(&card.scryfall_data, 1, None);
            let sent = request.clone();
            let failed = add_cards::add_failed(&card.scryfall_data.name, Board::Deck);
            let reply = authed
                .run_add(
                    "quick_add_card",
                    WriteKey::add(deck_id, id),
                    deck_id,
                    &sent,
                    &failed,
                    |c, s| async move { c.create_deck_card(deck_id, &request, &s).await },
                )
                .await;
            let deck_card = match reply {
                Written::Done(deck_card) => deck_card,
                // A lost earlier try added it: the deck holds the row that request made.
                Written::LandedEarlier => match write_repeat::landed_deck_card(deck_id, &sent) {
                    Some(deck_card) => deck_card,
                    None => return,
                },
                Written::AlreadyIn | Written::Failed => {
                    if mounted.get()
                        && let Some((typed, found)) =
                            ClosedSearch::reopen(&mut closed.write(), picked_id)
                    {
                        reopened.set(true);
                        query.set(typed);
                        results.set(found);
                        searching.set(false);
                        show.set(true);
                    }
                    return;
                }
            };
            let card_name = card.scryfall_data.name.clone();
            if mounted.get() {
                // The add lands well after its press, so it starts the settle itself.
                components::settle::watch();
                entries.write().push(DeckEntry { card, deck_card });
                on_added.call(());
            }
            undo.write().push(
                deck_id,
                UndoAction::Added {
                    card_id: id,
                    card_name: card_name.clone(),
                },
            );
            toast.info(
                format!("Added {card_name}"),
                ToastOptions::default().duration(TOAST_QUICK),
            );
        });
    };

    let shown = results();
    let last = shown.len().saturating_sub(1);
    let named = deck_cards::named_in_deck(&query(), &entries.read()).map(ToOwned::to_owned);
    // The first match is lit from the start, unless the search names a card the deck has: the matches are then other cards, and Enter picks one only once the arrow keys have.
    let lit = highlight()
        .or_else(|| named.is_none().then_some(0))
        .map(|i| i.min(last));
    let keyed = shown.clone();
    rsx! {
        div { class: "quick-add",
            div { class: "chip-row",
                CompactField {
                    id: QUICK_ADD_ID,
                    label: "Quick add",
                    class: "input input-compact match-field",
                    value: query(),
                    clear_label: "Clear the search",
                    on_clear: move |()| {
                        closed.set(None);
                        query.set(String::new());
                        results.set(Vec::new());
                        show.set(false);
                    },
                    on_focus: move |_| {
                        document::eval(
                            "const el = document.querySelector('.web-deck-cards-controls'); if (el) el.scrollTo({ top: 0, behavior: 'smooth' });",
                        );
                    },
                    on_input: move |typed| {
                        closed.set(None);
                        query.set(typed);
                    },
                    on_key: move |e: KeyboardEvent| match e.key() {
                        Key::ArrowDown => {
                            e.prevent_default();
                            highlight.set(Some(lit.map_or(0, |i| i.saturating_add(1)).min(last)));
                        }
                        Key::ArrowUp => {
                            e.prevent_default();
                            highlight.set(Some(lit.map_or(0, |i| i.saturating_sub(1))));
                        }
                        Key::Enter => {
                            if let Some(card) = lit.and_then(|i| keyed.get(i)).cloned()
                                && !searching()
                            {
                                e.prevent_default();
                                add(card);
                            }
                        }
                        // Escape closes the matches and keeps the text and the cursor.
                        Key::Escape => {
                            results.set(Vec::new());
                            show.set(false);
                        }
                        _ => {}
                    },
                }
            }
            if show() {
                MatchPane {
                    if searching() {
                        ResultChipsGhost { class: "btn-action match-btn", status: deck_cards::SEARCHING }
                    } else if shown.is_empty() {
                        // The server leaves the deck's own cards out, so an empty search may mean one of them.
                        match deck_cards::in_deck(&query(), &entries.read()) {
                            Some(name) => rsx! {
                                MatchNote { {deck_cards::already_in_deck(name)} }
                            },
                            None => rsx! {
                                MatchNote { "{deck_cards::NO_RESULTS}" }
                            },
                        }
                    } else {
                        if let Some(name) = named {
                            MatchNote { {deck_cards::already_in_deck(&name)} }
                        }
                        for (i, card) in shown.into_iter().enumerate() {
                            MatchButton {
                                key: "{card.scryfall_data.id}",
                                label: card.scryfall_data.name.clone(),
                                lit: Some(i) == lit,
                                index: i,
                                on_pick: move |()| add(card.clone()),
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// The card lands well after its press, so the add starts the watch, before the row comes in.
    #[test]
    fn an_added_card_starts_the_settle_before_its_row_comes_in() {
        let (before, _) = include_str!("quick_add.rs")
            .split_once("entries.write().push(DeckEntry { card, deck_card });")
            .expect("the add");
        assert!(
            before.trim_end().ends_with("components::settle::watch();"),
            "{before}"
        );
    }
}
