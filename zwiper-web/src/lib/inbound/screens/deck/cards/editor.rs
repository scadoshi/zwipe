//! The deck's editing engine, behind the Cards screen below the breakpoint
//! and the deck page on a wide window: the deck's entries, zone and
//! profile, the filter, the group and board rows, the selection the keys
//! move, the quantity bursts, moves, stars, printings and undo, each saved
//! as it happens. [`use_deck_editor`] holds it all, and [`row_view`] draws
//! one row with the actions its kind allows.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use components::keys::{focus_by_id, use_undo_key};
use components::{
    DeckEditActions, DeckHoverKeys, DeckRowHost, PickedCopy, TOAST_NORMAL, TOAST_QUICK,
    spawn_deck_write, use_back_online, use_deck_hover_keys, use_kept, use_mounted,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::price_currency::PriceCurrency;
use zwipe_core::domain::card::search_card::group_cards::GroupByOption;
use zwipe_core::domain::deck::deck_metrics::deck_price;
use zwipe_core::domain::deck::{Board, Deck, DeckEntry, DeckProfile, Quantity, TargetKind};
use zwipe_core::http::contracts::deck_card::{HttpCreateDeckCard, HttpPatchDeckCard};
use zwipe_ui::deck::copies;
use zwipe_ui::deck::form::Slot;
use zwipe_ui::deck_cards::{self, Boards, Burst, Bursts, Logged, Write, Zone};
use zwipe_ui::deck_signals::{Crossing, budget_crossing, land_count, land_crossing};
use zwipe_ui::filter::draft;
use zwipe_ui::generation::{Generation, Ticket};
use zwipe_ui::screens;
use zwipe_ui::stores::filters::FilterScope;
use zwipe_ui::stores::undo::{UNDO_FAILED, UndoAction, create_board_field};
use zwipe_ui::timing::QUANTITY_FLUSH;

use super::quick_add::QUICK_ADD_ID;
use super::signal_toast;
use crate::inbound::card_stores::CardStores;
use crate::inbound::cards::card_row::{CardOverlays, ShowRowArt};
use crate::inbound::cards::otag::{OtagDescribe, OtagExamplesOpen};
use crate::inbound::cards::send_to;
use crate::inbound::cards::stack_view::StackDetails;
use crate::inbound::chrome::authed::use_authed;
use crate::inbound::chrome::one_time_hint::{
    OneTimeHint, deck_page_hint, has_seen, open_and_record_hint,
};
use crate::inbound::chrome::shortcuts::{self, CardKey, DeckAction, ShortcutsScreen};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::remembered::{deck_slot, use_remembered};
use crate::inbound::router::Route;
use crate::inbound::telemetry;
use crate::outbound::{timer, view_memory};

/// The write `burst` makes for `card_id`, for a page that is closing to hand to the browser
/// itself. `None` when its taps cancelled out.
#[cfg(any(target_arch = "wasm32", test))]
fn burst_request(
    client: &ZwipeClient,
    session: &Session,
    deck_id: Uuid,
    card_id: Uuid,
    burst: Burst,
) -> Option<reqwest::Request> {
    let built = match burst.write() {
        Write::Nothing => return None,
        Write::Delete => client.delete_deck_card_request(deck_id, card_id, session),
        Write::Set(quantity) => {
            let patch = HttpPatchDeckCard::new(Some(quantity), None);
            client.update_deck_card_request(deck_id, card_id, patch, session)
        }
    };
    built.ok()
}

/// The write an undo of `card_id` still out makes, for a page that is closing: `added` puts the
/// card back, and `None` deletes an undone add. `burst` is the card's newer change, sent beside
/// it in no set order: a removal leaves nothing to put back, and a count goes in with the card.
#[cfg(any(target_arch = "wasm32", test))]
fn undo_request(
    client: &ZwipeClient,
    session: &Session,
    deck_id: Uuid,
    card_id: Uuid,
    added: Option<HttpCreateDeckCard>,
    burst: Option<Burst>,
) -> Option<reqwest::Request> {
    let built = if let Some(mut added) = added {
        match burst.map(|burst| burst.write()) {
            Some(Write::Delete) => return None,
            Some(Write::Set(quantity)) => added.quantity = quantity,
            Some(Write::Nothing) | None => {}
        }
        client.create_deck_card_request(deck_id, added, session)
    } else {
        client.delete_undone_deck_card_request(deck_id, card_id, session)
    };
    built.ok()
}

/// The name of `card_id`'s card, among `entries` or else the row `removed` from them.
fn card_name(entries: &[DeckEntry], removed: Option<&DeckEntry>, card_id: Uuid) -> String {
    entries
        .iter()
        .chain(removed)
        .find(|e| e.deck_card.scryfall_data_id == card_id)
        .map_or_default(|e| e.card.scryfall_data.name.clone())
}

/// The line `card_id`'s writes go out in: its oracle id, the same on every printing, from
/// `entries` or else the row `removed` from them.
fn lane_of(entries: &[DeckEntry], removed: Option<&DeckEntry>, card_id: Uuid) -> Uuid {
    entries
        .iter()
        .chain(removed)
        .find(|e| e.deck_card.scryfall_data_id == card_id)
        .map_or(card_id, |e| e.deck_card.oracle_id)
}

/// Settles `burst`'s entry on the undo log once its write is back, as [`Bursts::settle`] does. An
/// editor that has gone holds no bursts, so the burst's own entry is the answer there.
fn settle_burst(mut bursts: Signal<Bursts>, card_id: Uuid, burst: Burst) -> Option<Logged> {
    match bursts.try_write() {
        Ok(mut bursts) => bursts.settle(card_id, burst.logged),
        Err(_) => burst.logged,
    }
}

/// A change to a card besides its count, in the order a closing page sends them: a move off the
/// main board drops the star.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Mark {
    /// Its board.
    Place,
    /// Its star.
    Star,
    /// Its flag.
    Flag,
}

/// Each card's latest change of a kind that has no answer yet, by the ticket it was sent under.
type Marks = HashMap<(Uuid, Mark), (Ticket, HttpPatchDeckCard)>;

/// Each card's latest undone add or removal that has no answer yet, by the ticket it was sent under:
/// the add that puts a removed card back, or `None` for an undone add's delete.
type UndosOut = HashMap<Uuid, (Ticket, Option<HttpCreateDeckCard>)>;

/// What a key does on the deck cards screen besides the hover keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScreenKey {
    /// Focuses Quick add's search.
    QuickAdd,
    /// Opens the filter.
    Filter,
    /// Opens the filter at its Text section, the name field focused.
    FilterByName,
}

/// The screen action `key` stands for: `q` Quick add, `f` the filter and `/` the filter at its name
/// field ([`shortcuts::card_key`]).
/// Flipping a card is `v` and flagging it Shift+F, both hover keys, so `F` isn't the filter here.
fn screen_key(key: &str) -> Option<ScreenKey> {
    if key == "F" {
        return None;
    }
    match shortcuts::card_key(key) {
        Some(CardKey::Filter) => Some(ScreenKey::Filter),
        Some(CardKey::FilterByName) => Some(ScreenKey::FilterByName),
        _ => (key == shortcuts::QUICK_ADD_KEY).then_some(ScreenKey::QuickAdd),
    }
}

use zwipe_ui::deck_cards::keys::RowKind;
pub(crate) use zwipe_ui::deck_cards::listing::{Listed, RowMeta as Meta, board_of, list_rows};
use zwipe_ui::deck_cards::spot::Spot;
use zwipe_ui::write_repeat::WriteKey;

/// The engine's state and actions. `Copy`: every field is a signal, a memo
/// or a callback, which compare by identity.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Editor {
    /// The deck as fetched, with its warnings and command zone cards.
    pub deck: Signal<Option<Deck>>,
    /// The entries, the command zone stripped out.
    pub entries: Signal<Vec<DeckEntry>>,
    pub zone: Signal<Zone>,
    pub profile: Signal<Option<DeckProfile>>,
    pub loaded: Signal<bool>,
    pub tokens: Signal<Option<Vec<Card>>>,
    /// The filter sheet's filter.
    pub filter: Signal<CardQueryBuilder>,
    pub group_by: Signal<GroupByOption>,
    pub boards: Signal<Boards>,
    pub show_tokens: Signal<bool>,
    pub show_zone: Signal<bool>,
    /// Whether the list is narrowed to the flagged cards.
    pub flagged_only: Signal<bool>,
    /// The flagged cards' printing ids.
    pub flagged: Memo<HashSet<Uuid>>,
    pub show_art: Signal<bool>,
    pub collapsed: Signal<HashSet<String>>,
    pub selected: Signal<Option<Uuid>>,
    pub face: Signal<usize>,
    /// The face each card shows, the front where it has none: its row's art and preview, its
    /// stack image and its details follow it, and Flip and `v` turn it.
    pub faces: Signal<HashMap<Uuid, usize>>,
    pub printing: Signal<Option<(Card, Option<Slot>)>>,
    pub printing_open: Signal<bool>,
    pub filter_open: Signal<bool>,
    pub hint_open: Signal<bool>,
    pub listing: Memo<Listed>,
    pub meta: Memo<HashMap<Uuid, Meta>>,
    pub change_quantity: Callback<(Uuid, i32, bool)>,
    pub move_to_board: Callback<(Uuid, Board, bool)>,
    pub toggle_mvp: Callback<(Uuid, bool)>,
    pub toggle_flag: Callback<(Uuid, bool)>,
    /// Saves the printing sheet's pick: a deck card's copy, or a command zone card's printing
    /// (whose finish goes unused).
    pub save_printing: Callback<PickedCopy>,
    pub apply_undo: Callback<()>,
    pub reset_filter: Callback<()>,
    pub reload: Callback<()>,
}

/// What a move takes: the card, its target board, whether it records undo, the star to put
/// back once it lands, and an undo's toast and entry (raised on landing, put back on failure).
type MoveCard = (
    Uuid,
    Board,
    bool,
    Option<DateTime<Utc>>,
    Option<(String, UndoAction)>,
);

/// Who sets a flag: a toggle, which records undo, or an undo, which toasts its message once the
/// server takes it and goes back on the log if the write fails.
#[derive(Debug, Clone, PartialEq)]
enum FlagBy {
    /// The Flag button or Shift+F.
    Toggle,
    /// Undo, with its toast and its entry.
    Undo(String, Box<UndoAction>),
}

/// Who sets a star: a toggle, which records undo, or an undo, which toasts `message` once the
/// server takes it.
#[derive(Debug, Clone, PartialEq)]
enum StarBy {
    /// The Star button or Shift+S.
    Toggle,
    /// Undo, with its toast and its entry, which goes back on the log if the write fails.
    Undo(String, Box<UndoAction>),
    /// Undo's move back putting the star back once the move has landed: no record and no toast
    /// of its own; a refusal toasts the server's word and leaves the card unstarred.
    Quiet,
}

/// The engine for `deck_id`: fetches the deck and its tokens, parks the
/// filter on leave, and binds the keys (↑ ↓ move the selection, `+` and `-`
/// change its quantity, F flips it, `/` focuses Quick add, Ctrl+Z undoes). A first fetch that
/// fails sets `load_failed`; a later one leaves the deck shown. `welcome_open` opens the deck
/// page's own hint, on a visit that has none about the cards to show.
#[expect(
    clippy::too_many_lines,
    reason = "the engine's handlers share its signals and read as one piece"
)]
pub(crate) fn use_deck_editor(
    deck_id: Uuid,
    mut load_failed: Signal<bool>,
    welcome_open: Signal<bool>,
) -> Editor {
    let toast = use_toast();
    // The screen's image preview, which `i` opens for a card that shows no Image button.
    let overlays = try_use_context::<CardOverlays>();
    let authed = use_authed();
    let usage = telemetry::use_usage();
    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let CardStores {
        mut filters,
        mut undo,
        ..
    } = use_context();

    let restored = use_hook(|| filters.peek().restore(FilterScope::Cards, deck_id));
    let mut filter = use_signal(|| restored.clone().unwrap_or_default());
    let mut entries: Signal<Vec<DeckEntry>> = use_signal(Vec::new);
    let mut zone: Signal<Zone> = use_signal(Zone::default);
    let mut zone_cards: Signal<Vec<Card>> = use_signal(Vec::new);
    let mut profile: Signal<Option<DeckProfile>> = use_signal(|| None);
    let mut deck: Signal<Option<Deck>> = use_signal(|| None);
    let mut loaded = use_signal(|| false);
    let mut tokens: Signal<Option<Vec<Card>>> = use_signal(|| None);
    // The view as the user left it, so Back from a card or a search finds the deck as it was.
    // Group and Boards, like the filter and View, are kept for the tab's session per deck, so a reload finds them too.
    let group_by = use_remembered(
        deck_slot("deck group_by", deck_id),
        || GroupByOption::CardType,
        |group| view_memory::group_key(*group),
        |key: String| view_memory::group_from_key(&key),
    );
    let boards = use_remembered(
        deck_slot("deck boards", deck_id),
        Boards::default,
        |boards| view_memory::boards_key(*boards),
        |key| Some(view_memory::boards_from_key(key)),
    );
    let show_tokens = use_kept("deck show_tokens", || false);
    let show_zone = use_kept("deck show_zone", || true);
    let flagged_only = use_kept("deck flagged_only", || false);
    let show_art = use_kept("deck show_art", || true);
    use_context_provider(|| ShowRowArt(show_art));
    let collapsed: Signal<HashSet<String>> = use_kept("deck collapsed", HashSet::new);
    let mut selected: Signal<Option<Uuid>> = use_kept("deck selected", || None);
    let face = use_kept("deck face", || 0usize);
    let faces: Signal<HashMap<Uuid, usize>> = use_kept("deck faces", HashMap::new);
    // The Stacks view's reveal, which `d` moves as a click does; absent where the screen has no
    // stacks.
    let stack_details = try_use_context::<StackDetails>();
    let mut bursts = use_signal(Bursts::default);
    // A write lands even after the editor goes; what it then shows here waits on this.
    let mounted = use_mounted();
    let mut removed_rows: Signal<HashMap<Uuid, DeckEntry>> = use_signal(HashMap::new);
    let mut printing: Signal<Option<(Card, Option<Slot>)>> = use_kept("deck printing", || None);
    let mut printing_open = use_kept("deck printing_open", || false);
    let filter_open = use_signal(|| false);
    let hint_open = use_signal(|| false);
    let mut hint_fired = use_signal(|| false);

    let currency = move || -> PriceCurrency {
        profile
            .peek()
            .as_ref()
            .and_then(|p| p.price_target_currency)
            .unwrap_or_default()
    };
    let land_target = move || {
        profile
            .peek()
            .as_ref()
            .and_then(|p| p.own_target(TargetKind::Lands))
            .map(i32::from)
    };
    let budget = move || profile.peek().as_ref().and_then(|p| p.price_target);

    // The filter and sort are parked as they change, which the root saves for the tab's session, so a reload finds them; leaving
    // parks them again.
    use_effect(move || {
        let applied = filter.read().clone();
        filters.write().park(FilterScope::Cards, deck_id, applied);
    });
    use_drop(move || {
        if let Ok(applied) = filter.try_peek() {
            filters
                .write()
                .park(FilterScope::Cards, deck_id, applied.clone());
        }
    });

    // A read failed with the deck on screen, which stays as it was before the change that asked
    // for the read.
    let mut behind = use_signal(|| false);

    // Fetches the deck, first on mount and again after a fix made elsewhere.
    let reload = use_callback(move |()| {
        spawn(async move {
            let mut again = false;
            loop {
                if again {
                    // The changes made here since go in first, or this read would put the old
                    // ones back.
                    while components::writes_out(deck_id) || bursts.peek().has_open() {
                        components::writes_settled(deck_id, std::future::pending()).await;
                        if bursts.peek().has_open() {
                            timer::sleep(QUANTITY_FLUSH).await;
                        }
                    }
                } else {
                    // This deck's writes out land first, so the reply holds them, unless one
                    // stalls.
                    components::writes_settled(deck_id, timer::sleep(components::SETTLE_WAIT))
                        .await;
                }
                // Asked before the request, so a save that lands during the read still counts.
                let early = components::writes_out(deck_id);
                let begun = components::writes_begun();
                let fetch =
                    |c: ZwipeClient, s: Session| async move { c.fetch_deck(deck_id, &s).await };
                // Quiet: the page says a first load that failed.
                let fetched = authed.run_quiet("load_deck", fetch).await;
                let Some(fetched) = fetched else {
                    if *loaded.peek() {
                        behind.set(true);
                    } else {
                        load_failed.set(true);
                    }
                    return;
                };
                // A change made during the read may be missing from it, and the deck on screen
                // has it.
                if *loaded.peek()
                    && (components::writes_begun() != begun || bursts.peek().has_open())
                {
                    again = true;
                    continue;
                }
                let held = Zone::of_deck(&fetched);
                let mut list = fetched.entries.clone();
                held.strip(&mut list);
                zone.set(held);
                zone_cards.set(fetched.command_zone_cards.clone());
                profile.set(Some(fetched.deck_profile.clone()));
                entries.set(list);
                deck.set(Some(fetched));
                loaded.set(true);
                behind.set(false);
                if !early {
                    return;
                }
                // Read ahead of a save still out, so it is read again once that is in.
                again = true;
            }
        });
    });
    use_back_online(use_callback(move |()| {
        if *behind.peek() {
            reload.call(());
        }
    }));
    use_hook(move || {
        reload.call(());
        spawn(async move {
            let found = authed
                .run_quiet("load_tokens", |c, s| async move {
                    c.fetch_deck_tokens(deck_id, &s).await
                })
                .await;
            tokens.set(Some(found.unwrap_or_default()));
        });
    });

    // One hint a visit, once the deck is in and says whether it has cards for theirs.
    use_effect(move || {
        let has_cards = !entries.read().is_empty();
        if !loaded() || *hint_fired.peek() {
            return;
        }
        if let Some(hint) = deck_page_hint(has_cards, |hint| has_seen(session, hint)) {
            hint_fired.set(true);
            let open = if hint == OneTimeHint::DeckCards {
                hint_open
            } else {
                welcome_open
            };
            open_and_record_hint(hint, session, client, open);
        }
    });

    // Narrowed to the flagged cards, the list holds only those, with no command zone.
    let display = use_memo(move || {
        let only = flagged_only();
        let shown = deck_cards::shown_flagged(&entries.read(), only);
        let zone = if only {
            Zone::default()
        } else {
            zone.read().clone()
        };
        deck_cards::pass(&shown, &zone, &filter.read(), group_by())
    });
    let flagged = use_memo(move || deck_cards::flagged_ids(&entries.read()));
    // Flagged turns itself off once the last flag goes, so the deck shows again. It waits for the
    // deck, since a kept Flagged on a return meets an empty list until the fetch lands.
    use_effect(move || {
        if !loaded() {
            return;
        }
        let count = flagged.read().len();
        let on = *flagged_only.peek();
        if on && !deck_cards::flagged_only_stays(on, count) {
            let mut flagged_only = flagged_only;
            flagged_only.set(false);
        }
    });
    use_context_provider(|| components::Flagged(flagged.into()));
    let deck_total = use_memo(move || copies::deck_total(&entries.read(), zone.read().filled()));
    let card_limit = use_memo(move || {
        copies::card_limit(
            session
                .read()
                .as_ref()
                .is_none_or(|s| s.user.email_verified_at.is_some()),
        )
    });
    use_context_provider(|| components::CopyRoom::new(deck_total.into(), card_limit.into()));
    let meta = use_memo(move || deck_cards::listing::meta_of(&entries.read()));

    // Raises the land and budget toasts for a change from `before`.
    let crossings = move |before: &[DeckEntry]| {
        let after = entries.peek().clone();
        let cur = currency();
        let lands = land_crossing(
            land_target(),
            land_count(before),
            land_count(&after),
            Crossing::Both,
        );
        let zone_now = zone_cards.peek().clone();
        let price = budget_crossing(
            budget(),
            cur,
            deck_price(before, &zone_now, cur),
            deck_price(&after, &zone_now, cur),
        );
        signal_toast(toast, lands);
        signal_toast(toast, price);
    };

    // The bursts whose write has no answer yet, by card: a page that goes cancels it, so they go
    // out with the page again.
    let mut out: Signal<HashMap<Uuid, Burst>> = use_signal(HashMap::new);
    let answered = move |card_id: Uuid, burst: Burst| {
        let mut out = out;
        if let Ok(mut out) = out.try_write()
            && out.get(&card_id) == Some(&burst)
        {
            out.remove(&card_id);
        }
    };
    // The moves, stars and flags with no answer yet, the ones waiting behind an earlier write of
    // the card's included, for the same page to send.
    let marks: Signal<Marks> = use_signal(HashMap::new);
    let mark_tickets = use_signal(Generation::default);
    let mark = move |card_id: Uuid, kind: Mark, patch: HttpPatchDeckCard| {
        let (mut marks, mut mark_tickets) = (marks, mark_tickets);
        let ticket = mark_tickets.write().next_ticket();
        marks.write().insert((card_id, kind), (ticket, patch));
        ticket
    };
    let marked = move |card_id: Uuid, kind: Mark, ticket: Ticket| {
        let mut marks = marks;
        if let Ok(mut marks) = marks.try_write()
            && marks
                .get(&(card_id, kind))
                .is_some_and(|(at, _)| *at == ticket)
        {
            marks.remove(&(card_id, kind));
        }
    };
    // The undone adds and removals out, by card, for a page that closes behind another save.
    let undos_out: Signal<UndosOut> = use_signal(HashMap::new);
    let undo_sent = move |card_id: Uuid, added: Option<HttpCreateDeckCard>| {
        let (mut undos_out, mut mark_tickets) = (undos_out, mark_tickets);
        let ticket = mark_tickets.write().next_ticket();
        undos_out.write().insert(card_id, (ticket, added));
        ticket
    };
    let undo_answered = move |card_id: Uuid, ticket: Ticket| {
        let mut undos_out = undos_out;
        if let Ok(mut undos) = undos_out.try_write()
            && undos.get(&card_id).is_some_and(|(at, _)| *at == ticket)
        {
            undos.remove(&card_id);
        }
    };
    // A quantity undo's toast and entry, by card, until its debounced write lands: the toast
    // shows then, and a failed write puts the entry back on the log so the undo can be tried
    // again.
    let mut undo_retry: Signal<HashMap<Uuid, (String, UndoAction)>> = use_signal(HashMap::new);
    // The cards whose delete was refused after Undo put them back: the server still has them, so
    // the undo waiting on that delete sends nothing.
    let mut kept: Signal<HashSet<Uuid>> = use_signal(HashSet::new);
    // Sends a card's due burst, in the root so it lands even after the editor goes, and after the
    // card's earlier writes, as its undo goes after it. What
    // it needs from the editor's own state is read now, and what it shows there afterwards
    // waits on `mounted`.
    let flush = move |card_id: Uuid, burst: Burst| {
        let mut out = out;
        out.write().insert(card_id, burst);
        let (mut rows, mut retries, mut entries) = (removed_rows, undo_retry, entries);
        let removed = rows.write().remove(&card_id);
        let retry = retries.write().remove(&card_id);
        // A last copy has already left the entries for `removed`.
        let name = card_name(&entries.peek(), removed.as_ref(), card_id);
        let lane = lane_of(&entries.peek(), removed.as_ref(), card_id);
        spawn_deck_write(deck_id, lane, async move {
            let mut undo = undo;
            let mut put_back = {
                let retry = retry.clone();
                move || {
                    if let Some((_, entry)) = retry.clone() {
                        undo.write().push(deck_id, entry);
                    }
                }
            };
            let landed = move || {
                if let Some((message, _)) = retry.clone() {
                    toast.info(message, ToastOptions::default().duration(TOAST_QUICK));
                }
            };
            // Only a quantity write can fail with an entry still on the log: a removal's entry
            // is its own, and taps that cancel out leave none.
            if !matches!(burst.write(), Write::Set(_)) {
                settle_burst(bursts, card_id, burst);
            }
            match burst.write() {
                Write::Nothing => {
                    answered(card_id, burst);
                    landed();
                }
                Write::Delete => {
                    // A lost earlier try that removed it reads as removed.
                    let reply = authed
                        .run_write_named(
                            "change_quantity",
                            WriteKey::remove_card(deck_id, card_id),
                            Some(&screens::deck_cards::copies_failed(&name)),
                            |c, s| async move { c.delete_deck_card(deck_id, card_id, &s).await },
                        )
                        .await
                        .or_landed(|| ());
                    answered(card_id, burst);
                    if reply.is_some() {
                        landed();
                        return;
                    }
                    put_back();
                    let logged = undo.write().take_newest(deck_id, |a| {
                        matches!(a, UndoAction::Removed { entry, .. } if entry.deck_card.scryfall_data_id == card_id)
                    });
                    if logged.is_none()
                        && let Ok(mut kept) = kept.try_write()
                    {
                        kept.insert(card_id);
                    }
                    if !mounted.get() {
                        return;
                    }
                    let back = entries
                        .peek()
                        .iter()
                        .any(|e| e.deck_card.scryfall_data_id == card_id);
                    if let (false, Some(mut restored)) = (back, removed) {
                        if let Ok(quantity) = Quantity::new(burst.baseline) {
                            restored.deck_card.quantity = quantity;
                        }
                        entries.write().push(restored);
                    }
                }
                Write::Set(quantity) => {
                    let request = HttpPatchDeckCard::new(Some(quantity), None);
                    let reply = authed
                        .try_run_quiet("change_quantity", |c, s| async move {
                            c.update_deck_card(deck_id, card_id, &request, &s).await
                        })
                        .await;
                    answered(card_id, burst);
                    let still_logged = settle_burst(bursts, card_id, burst);
                    if reply.is_ok() {
                        landed();
                        return;
                    }
                    toast.error(
                        screens::deck_cards::copies_failed(&name),
                        ToastOptions::default().duration(TOAST_NORMAL),
                    );
                    put_back();
                    if let Some(logged) = still_logged {
                        logged.take(&mut undo.write(), deck_id, card_id);
                    }
                    if mounted.get()
                        && let Ok(quantity) = Quantity::new(burst.baseline)
                        && let Some(entry) = entries
                            .write()
                            .iter_mut()
                            .find(|e| e.deck_card.scryfall_data_id == card_id)
                    {
                        entry.deck_card.quantity = quantity;
                    }
                }
            }
        });
    };
    // Bursts still waiting on their timer go out as the editor goes, rather than with it,
    // each exactly once: a burst whose timer fired has already left `bursts`.
    use_drop(move || {
        let Ok(mut open) = bursts.try_write() else {
            return;
        };
        for (card_id, burst) in open.drain() {
            flush(card_id, burst);
        }
    });
    // A reload or a closed tab drops no component, so the page hands these and the ones out to
    // the browser as it goes. Sent twice they change nothing more: a quantity is absolute, and a
    // card already gone, or already back, is refused.
    #[cfg(target_arch = "wasm32")]
    use_hook(move || {
        std::rc::Rc::new(crate::outbound::leaving::on_leave(move || {
            let Some(current) = telemetry::usable(session.peek().clone(), Utc::now()) else {
                return;
            };
            // A card's newer taps already count its write that is out.
            let mut leaving = std::mem::take(&mut *out.write());
            leaving.extend(bursts.write().drain());
            let mut undos_out = undos_out;
            for (card_id, (_, added)) in std::mem::take(&mut *undos_out.write()) {
                let burst = leaving.get(&card_id).copied();
                let request =
                    undo_request(&client.peek(), &current, deck_id, card_id, added, burst);
                if let Some(request) = request
                    && let Err(e) = crate::outbound::leaving::fetch(&request)
                {
                    tracing::warn!("undo not sent on leaving: {e:?}");
                }
            }
            for (card_id, burst) in leaving {
                let request = burst_request(&client.peek(), &current, deck_id, card_id, burst);
                if let Some(request) = request
                    && let Err(e) = crate::outbound::leaving::fetch(&request)
                {
                    tracing::warn!("change_quantity not sent on leaving: {e:?}");
                }
            }
            let mut marks = marks;
            let mut left: Vec<_> = std::mem::take(&mut *marks.write()).into_iter().collect();
            left.sort_by_key(|((_, kind), _)| *kind);
            for ((card_id, _), (_, patch)) in left {
                let request = client
                    .peek()
                    .update_deck_card_request(deck_id, card_id, patch, &current);
                if let Ok(request) = request
                    && let Err(e) = crate::outbound::leaving::fetch(&request)
                {
                    tracing::warn!("a card's change not sent on leaving: {e:?}");
                }
            }
        }))
    });
    let change_quantity = use_callback(move |(card_id, delta, record): (Uuid, i32, bool)| {
        let current = meta.peek().get(&card_id).map_or(1, |m| m.qty);
        let Some(target) = current.checked_add(delta) else {
            return;
        };
        // A card holds at most `Quantity::MAX` copies: past it, `+` and its key do nothing. At
        // the deck's card limit the key still sends, and the server refuses it.
        if delta > 0 && target > Quantity::MAX {
            return;
        }
        let before = entries.peek().clone();
        if target < 1 {
            let Some(entry) = before
                .iter()
                .find(|e| e.deck_card.scryfall_data_id == card_id)
                .cloned()
            else {
                return;
            };
            usage
                .peek()
                .record_removal(deck_id, entry.card.scryfall_data.oracle_id);
            removed_rows.write().insert(card_id, entry.clone());
            // The stacks' drawer is outside what settles, so the change starts the watch itself.
            components::settle::watch();
            if record {
                let baseline = bursts.peek().baseline(card_id).unwrap_or(current);
                bursts.write().forget(&mut undo.write(), deck_id, card_id);
                undo.write().push(
                    deck_id,
                    UndoAction::Removed {
                        entry: Box::new(entry),
                        baseline,
                    },
                );
            }
            entries
                .write()
                .retain(|e| e.deck_card.scryfall_data_id != card_id);
            crossings(&before);
        } else {
            if let Ok(quantity) = Quantity::new(target)
                && let Some(entry) = entries
                    .write()
                    .iter_mut()
                    .find(|e| e.deck_card.scryfall_data_id == card_id)
            {
                entry.deck_card.quantity = quantity;
            }
            crossings(&before);
        }
        // A recorded tap that keeps the row goes on the undo log as the row changes; a removal
        // recorded its own entry above.
        let generation = if record && target >= 1 {
            let name = before
                .iter()
                .find(|e| e.deck_card.scryfall_data_id == card_id)
                .map_or_default(|e| e.card.scryfall_data.name.clone());
            bursts
                .write()
                .record_tap(&mut undo.write(), deck_id, card_id, &name, current, delta)
        } else {
            bursts.write().tap(card_id, current, delta)
        };
        spawn(async move {
            timer::sleep(QUANTITY_FLUSH).await;
            let Some(burst) = bursts.write().due(card_id, generation) else {
                return;
            };
            flush(card_id, burst);
        });
    });

    // Sets a row's star time at once and patches the star to match. A toggle records undo once
    // the server takes it; an undo raises its toast then, so a refusal shows alone.
    let set_star = use_callback(
        move |(card_id, at, by): (Uuid, Option<DateTime<Utc>>, StarBy)| {
            let Some(entry) = entries
                .peek()
                .iter()
                .find(|e| e.deck_card.scryfall_data_id == card_id)
                .cloned()
            else {
                return;
            };
            let old = entry.deck_card.mvp_at;
            let card_name = entry.card.scryfall_data.name;
            let mut set_mvp = move |at| {
                if let Some(e) = entries
                    .write()
                    .iter_mut()
                    .find(|e| e.deck_card.scryfall_data_id == card_id)
                {
                    e.deck_card.mvp_at = at;
                }
            };
            set_mvp(at);
            let lane = entry.deck_card.oracle_id;
            let request = HttpPatchDeckCard::with_mvp(at.is_some());
            let ticket = mark(card_id, Mark::Star, request.clone());
            spawn_deck_write(deck_id, lane, async move {
                let name = match by {
                    StarBy::Toggle => "toggle_mvp",
                    StarBy::Undo(..) | StarBy::Quiet => "undo",
                };
                let failed = screens::deck_cards::star_failed(&card_name, at.is_some());
                let reply = authed
                    .try_run_quiet(name, |c, s| async move {
                        c.update_deck_card(deck_id, card_id, &request, &s).await
                    })
                    .await;
                marked(card_id, Mark::Star, ticket);
                if let Ok(saved) = reply {
                    if mounted.get() {
                        set_mvp(saved.mvp_at);
                    }
                    match by {
                        StarBy::Toggle => undo.write().push(
                            deck_id,
                            UndoAction::MvpToggled {
                                card_id,
                                card_name,
                                before: old,
                            },
                        ),
                        StarBy::Undo(message, _) => {
                            toast.info(message, ToastOptions::default().duration(TOAST_QUICK));
                        }
                        StarBy::Quiet => {}
                    }
                } else {
                    toast.error(failed, ToastOptions::default().duration(TOAST_NORMAL));
                    if mounted.get() {
                        set_mvp(old);
                    }
                    // A failed undo goes back on the log, to try again.
                    if let StarBy::Undo(_, entry) = by {
                        undo.write().push(deck_id, *entry);
                    }
                }
            });
        },
    );

    // A move to `target`. Off the main board a card loses its star, as the server drops it, and
    // the undo entry keeps the star time; `restar` stars it again in the same write, for undo's
    // move back, in a write of its own once the move lands, so a refused star can't take the move
    // with it; `landed` is undo's toast, raised only then.
    let move_card = use_callback(move |(card_id, target, record, restar, landed): MoveCard| {
        let Some(entry) = entries
            .peek()
            .iter()
            .find(|e| e.deck_card.scryfall_data_id == card_id)
            .cloned()
        else {
            return;
        };
        let from = entry.deck_card.board;
        if from == target {
            return;
        }
        let moved = screens::deck_cards::moved_to(
            *entry.deck_card.quantity,
            &entry.card.scryfall_data.name,
            target,
        );
        let was_starred = entry.deck_card.mvp_at;
        let unstars = target != Board::Deck;
        let failed = screens::deck_cards::move_failed(&entry.card.scryfall_data.name, target);
        // A recorded move's undo entry, logged once the server takes the move, so a refused one
        // leaves nothing to undo.
        let recorded = record.then(|| UndoAction::MovedBoard {
            card_id,
            card_name: entry.card.scryfall_data.name,
            from,
            starred: was_starred.filter(|_| unstars),
        });
        let mut set_board = move |board: Board, mvp_at: Option<DateTime<Utc>>| {
            if let Some(e) = entries
                .write()
                .iter_mut()
                .find(|e| e.deck_card.scryfall_data_id == card_id)
            {
                e.deck_card.board = board;
                e.deck_card.mvp_at = mvp_at;
            }
        };
        components::settle::watch();
        set_board(target, if unstars { None } else { was_starred });
        let lane = entry.deck_card.oracle_id;
        let request = HttpPatchDeckCard::new(None, Some(target.display_name().to_owned()));
        let ticket = mark(card_id, Mark::Place, request.clone());
        spawn_deck_write(deck_id, lane, async move {
            let reply = authed
                .try_run_quiet("move_board", |c, s| async move {
                    c.update_deck_card(deck_id, card_id, &request, &s).await
                })
                .await;
            marked(card_id, Mark::Place, ticket);
            // The reply carries the star as the server left it.
            if let Ok(saved) = reply {
                if let Some(entry) = recorded {
                    undo.write().push(deck_id, entry);
                    toast.info(moved, ToastOptions::default().duration(TOAST_QUICK));
                }
                if let Some((message, _)) = landed {
                    toast.info(message, ToastOptions::default().duration(TOAST_QUICK));
                }
                if mounted.get() {
                    set_board(target, saved.mvp_at);
                    if restar.is_some() {
                        set_star.call((card_id, restar, StarBy::Quiet));
                    }
                } else if restar.is_some() {
                    // The editor is gone: the star still goes back on, with nothing to show.
                    let star = HttpPatchDeckCard::with_mvp(true);
                    authed
                        .run_quiet("undo", |c, s| async move {
                            c.update_deck_card(deck_id, card_id, &star, &s).await
                        })
                        .await;
                }
            } else {
                toast.error(failed, ToastOptions::default().duration(TOAST_NORMAL));
                if mounted.get() {
                    set_board(from, was_starred);
                }
                // A failed undo goes back on the log, to try again.
                if let Some((_, entry)) = landed {
                    undo.write().push(deck_id, entry);
                }
            }
        });
    });
    let move_to_board = use_callback(move |(card_id, target, record): (Uuid, Board, bool)| {
        move_card.call((card_id, target, record, None, None));
    });

    // Sets a row's flag at once and patches it to match. A toggle records undo once the server
    // takes it; an undo raises its toast then, and goes back on the log if the write fails.
    let set_flag = use_callback(move |(card_id, on, by): (Uuid, bool, FlagBy)| {
        let Some(entry) = entries
            .peek()
            .iter()
            .find(|e| e.deck_card.scryfall_data_id == card_id)
            .cloned()
        else {
            return;
        };
        let old = entry.deck_card.flagged;
        let card_name = entry.card.scryfall_data.name;
        let mut set = move |on: bool| {
            if let Some(e) = entries
                .write()
                .iter_mut()
                .find(|e| e.deck_card.scryfall_data_id == card_id)
            {
                e.deck_card.flagged = on;
            }
        };
        set(on);
        let lane = entry.deck_card.oracle_id;
        let request = HttpPatchDeckCard::with_flagged(on);
        let ticket = mark(card_id, Mark::Flag, request.clone());
        spawn_deck_write(deck_id, lane, async move {
            let name = match by {
                FlagBy::Toggle => "toggle_flag",
                FlagBy::Undo(..) => "undo",
            };
            let failed = screens::deck_cards::flag_failed(&card_name, on);
            let reply = authed
                .try_run_quiet(name, |c, s| async move {
                    c.update_deck_card(deck_id, card_id, &request, &s).await
                })
                .await;
            marked(card_id, Mark::Flag, ticket);
            if let Ok(saved) = reply {
                if mounted.get() {
                    set(saved.flagged);
                }
                match by {
                    FlagBy::Toggle => undo.write().push(
                        deck_id,
                        UndoAction::FlagToggled {
                            card_id,
                            card_name,
                            before: old,
                        },
                    ),
                    FlagBy::Undo(message, _) => {
                        toast.info(message, ToastOptions::default().duration(TOAST_QUICK));
                    }
                }
            } else {
                toast.error(failed, ToastOptions::default().duration(TOAST_NORMAL));
                if mounted.get() {
                    set(old);
                }
                if let FlagBy::Undo(_, entry) = by {
                    undo.write().push(deck_id, *entry);
                }
            }
        });
    });
    let toggle_flag = use_callback(move |(card_id, flagged): (Uuid, bool)| {
        set_flag.call((card_id, !flagged, FlagBy::Toggle));
    });

    let toggle_mvp = use_callback(move |(card_id, starred): (Uuid, bool)| {
        // A star adds or takes a featured card, which moves the cards under the strip.
        components::settle::watch();
        set_star.call((card_id, (!starred).then(Utc::now), StarBy::Toggle));
    });

    // "Printing saved" shows once the write lands; a failed write shows only its error.
    let saved_toast = move || {
        toast.info(
            screens::printing_sheet::SAVED.to_string(),
            ToastOptions::default().duration(TOAST_QUICK),
        );
    };
    let save_printing = use_callback(move |pick: PickedCopy| {
        let PickedCopy {
            card: picked,
            finish,
        } = pick;
        let Some((old_card, slot)) = printing.peek().clone() else {
            return;
        };
        let old_id = old_card.scryfall_data.id;
        let new_id = picked.scryfall_data.id;
        spawn_deck_write(deck_id, Uuid::new_v4(), async move {
            if let Some(slot) = slot {
                let request = slot.update_request(Some(new_id));
                if authed
                    .run("change_printing", |c, s| async move {
                        c.update_deck_profile(deck_id, &request, &s).await
                    })
                    .await
                    .is_some()
                {
                    undo.write().push(
                        deck_id,
                        UndoAction::CommandZonePrintingChanged {
                            slot,
                            old_card: Box::new(old_card),
                            new_id,
                        },
                    );
                    saved_toast();
                    if mounted.get() {
                        components::deck_cursor::follow_card(old_id, new_id);
                        *zone.write().slot_mut(slot) = Some(picked.clone());
                        printing.set(Some((picked, Some(slot))));
                        let open_row = *selected.peek();
                        if let Some(open) = open_row {
                            selected.set(Some(Spot::follow(open, old_id, new_id)));
                        }
                    }
                }
                return;
            }
            let old_finish = deck_cards::copy_finish(&entries.peek(), &old_card)
                .unwrap_or_else(|| CardFinish::default_for(&old_card.scryfall_data));
            let request = deck_cards::copy_patch(old_id, new_id, finish);
            if authed
                .run("change_printing", |c, s| async move {
                    c.update_deck_card(deck_id, old_id, &request, &s).await
                })
                .await
                .is_some()
            {
                undo.write().push(
                    deck_id,
                    UndoAction::PrintingChanged {
                        old_card: Box::new(old_card),
                        old_finish,
                        new_id,
                    },
                );
                saved_toast();
                if !mounted.get() {
                    return;
                }
                components::deck_cursor::follow_card(old_id, new_id);
                // The open details follow the card to its new printing.
                if let Some(details) = stack_details {
                    details.rekey(old_id, new_id);
                }
                if let Some(e) = entries
                    .write()
                    .iter_mut()
                    .find(|e| e.deck_card.scryfall_data_id == old_id)
                {
                    e.card = picked.clone();
                    e.deck_card.scryfall_data_id = new_id;
                    e.deck_card.finish = finish;
                }
                printing.set(Some((picked, None)));
                let open_row = *selected.peek();
                if let Some(open) = open_row {
                    selected.set(Some(Spot::follow(open, old_id, new_id)));
                }
            }
        });
    });

    let apply_undo = use_callback(move |()| {
        // An undo can add or take a featured card and move the cards under it.
        components::settle::watch();
        let popped = undo.write().pop(deck_id);
        let Some(action) = popped else {
            return;
        };
        let quick = ToastOptions::default().duration(TOAST_QUICK);
        if deck_cards::is_stale(&action, &entries.peek(), &zone.peek()) {
            toast.info("Already changed".to_string(), quick);
            return;
        }
        if matches!(
            action,
            UndoAction::MvpToggled {
                before: Some(_),
                ..
            }
        ) && deck_cards::mvp_count(&entries.peek()) >= deck_cards::MAX_MVPS
        {
            toast.info(screens::deck_cards::MVP_CAP_REACHED.to_string(), quick);
            return;
        }
        // The toast, raised once the undo's write lands.
        let message = deck_cards::undo_message(&action);
        // The entry, to put back on the log if its write fails, so the undo can be tried again.
        let retry = action.clone();
        let mut put_back = {
            let retry = retry.clone();
            move || undo.write().push(deck_id, retry.clone())
        };
        match action {
            UndoAction::Added { card_id, .. } => {
                let row = entries
                    .peek()
                    .iter()
                    .find(|e| e.deck_card.scryfall_data_id == card_id)
                    .cloned();
                entries
                    .write()
                    .retain(|e| e.deck_card.scryfall_data_id != card_id);
                let lane = row.as_ref().map_or(card_id, |r| r.deck_card.oracle_id);
                let ticket = undo_sent(card_id, None);
                spawn_deck_write(deck_id, lane, async move {
                    let deleted =
                        authed
                            .try_run_saying(
                                "undo",
                                |e| e.user_message_or(UNDO_FAILED),
                                |c, s| async move {
                                    c.delete_undone_deck_card(deck_id, card_id, &s).await
                                },
                            )
                            .await;
                    undo_answered(card_id, ticket);
                    if deleted.is_ok() {
                        toast.info(message, quick);
                    } else {
                        if let Some(row) = row.filter(|_| mounted.get()) {
                            entries.write().push(row);
                        }
                        put_back();
                    }
                });
            }
            UndoAction::SentTo {
                card_id,
                deck_id: target,
                deck_name,
                board,
                copies,
                ..
            } => {
                // Takes back only what the send added, from the board it went to; a card that
                // moved boards or left the deck it went to is left alone.
                spawn_deck_write(target, Uuid::new_v4(), async move {
                    let took_back = authed
                        .try_run_saying(
                            "undo",
                            |e| e.user_message_or(UNDO_FAILED),
                            |c, s| async move {
                                send_to::take_back(&c, &s, target, card_id, board, copies).await
                            },
                        )
                        .await;
                    match took_back {
                        Ok(true) => toast.info(message, quick),
                        Ok(false) => {
                            toast.info(zwipe_ui::send_to::left_alone(&deck_name), quick);
                        }
                        Err(_) => put_back(),
                    }
                });
            }
            UndoAction::Removed { entry, baseline } => {
                // The undone removal leaves the tally it made, if it hasn't flushed yet.
                usage
                    .peek()
                    .take_back_removal(deck_id, entry.card.scryfall_data.oracle_id);
                let mut entry = *entry;
                if let Ok(quantity) = Quantity::new(baseline) {
                    entry.deck_card.quantity = quantity;
                }
                let card_id = entry.deck_card.scryfall_data_id;
                // A removal still waiting for more taps never goes out.
                if bursts.write().drop_removal(card_id, baseline) {
                    removed_rows.write().remove(&card_id);
                    undo_retry.write().remove(&card_id);
                    entries.write().push(entry);
                    toast.info(message, quick);
                    return;
                }
                kept.write().remove(&card_id);
                let request = HttpCreateDeckCard::new(
                    &entry.card.scryfall_data,
                    baseline,
                    create_board_field(entry.deck_card.board),
                )
                .with_mvp_at(entry.deck_card.mvp_at)
                .with_finish(Some(
                    entry.deck_card.shown_finish(&entry.card.scryfall_data),
                ));
                let flagged = entry.deck_card.flagged;
                // A page that goes now must not remove it again.
                out.write().remove(&card_id);
                let lane = entry.deck_card.oracle_id;
                entries.write().push(entry);
                let ticket = undo_sent(card_id, Some(request.clone()));
                spawn_deck_write(deck_id, lane, async move {
                    if kept.try_write().is_ok_and(|mut kept| kept.remove(&card_id)) {
                        undo_answered(card_id, ticket);
                        return;
                    }
                    let reply = authed
                        .try_run_saying(
                            "undo",
                            |e| e.user_message_or(UNDO_FAILED),
                            |c, s| async move { c.create_deck_card(deck_id, &request, &s).await },
                        )
                        .await;
                    undo_answered(card_id, ticket);
                    if let Ok(mut saved) = reply {
                        // The create carries no flag: a flagged row stays flagged and is
                        // patched to match.
                        let reflag = deck_cards::needs_reflag(flagged, &saved);
                        saved.flagged |= reflag;
                        let mut set_flag = move |on: bool| {
                            if mounted.get()
                                && let Some(e) = entries
                                    .write()
                                    .iter_mut()
                                    .find(|e| e.deck_card.scryfall_data_id == card_id)
                            {
                                e.deck_card.flagged = on;
                            }
                        };
                        if mounted.get()
                            && let Some(e) = entries
                                .write()
                                .iter_mut()
                                .find(|e| e.deck_card.scryfall_data_id == card_id)
                        {
                            e.deck_card = saved;
                        }
                        toast.info(message, quick);
                        if reflag {
                            let request = HttpPatchDeckCard::with_flagged(true);
                            let flag = authed
                                .try_run_saying(
                                    "undo",
                                    |e| e.user_message_or(UNDO_FAILED),
                                    |c, s| async move {
                                        c.update_deck_card(deck_id, card_id, &request, &s).await
                                    },
                                )
                                .await;
                            if flag.is_err() {
                                set_flag(false);
                            }
                        }
                    } else {
                        if mounted.get() {
                            entries
                                .write()
                                .retain(|e| e.deck_card.scryfall_data_id != card_id);
                        }
                        put_back();
                    }
                });
            }
            UndoAction::QuantityChanged {
                card_id,
                net,
                baseline,
                ..
            } => {
                bursts
                    .write()
                    .unlog(card_id, deck_cards::Logged { net, baseline });
                undo_retry.write().insert(card_id, (message, retry));
                change_quantity.call((card_id, net.saturating_neg(), /* record */ false));
            }
            UndoAction::MovedBoard {
                card_id,
                from,
                starred,
                ..
            } => {
                // Back on the main board the star follows once the move lands, unless the deck
                // already has its three MVPs; the toast waits for the move too.
                let wants_star = starred.filter(|_| from == Board::Deck);
                let capped = wants_star.is_some()
                    && deck_cards::mvp_count(&entries.peek()) >= deck_cards::MAX_MVPS;
                if capped {
                    toast.info(
                        screens::deck_cards::MVP_CAP_REACHED.to_string(),
                        ToastOptions::default().duration(TOAST_QUICK),
                    );
                }
                move_card.call((
                    card_id,
                    from,
                    /* record */ false,
                    wants_star.filter(|_| !capped),
                    Some((message, retry)),
                ));
            }
            UndoAction::MvpToggled {
                card_id, before, ..
            } => {
                set_star.call((card_id, before, StarBy::Undo(message, Box::new(retry))));
            }
            UndoAction::FlagToggled {
                card_id, before, ..
            } => {
                set_flag.call((card_id, before, FlagBy::Undo(message, Box::new(retry))));
            }
            UndoAction::PrintingChanged {
                old_card,
                old_finish,
                new_id,
            } => {
                let old_card = *old_card;
                let old_id = old_card.scryfall_data.id;
                components::deck_cursor::follow_card(new_id, old_id);
                if let Some(details) = stack_details {
                    details.rekey(new_id, old_id);
                }
                let mut shown = None;
                if let Some(e) = entries
                    .write()
                    .iter_mut()
                    .find(|e| e.deck_card.scryfall_data_id == new_id)
                {
                    shown = Some((
                        std::mem::replace(&mut e.card, old_card),
                        std::mem::replace(&mut e.deck_card.finish, old_finish),
                    ));
                    e.deck_card.scryfall_data_id = old_id;
                }
                let open_row = *selected.peek();
                if let Some(open) = open_row {
                    selected.set(Some(Spot::follow(open, new_id, old_id)));
                }
                let request = deck_cards::copy_patch(new_id, old_id, old_finish);
                spawn_deck_write(deck_id, Uuid::new_v4(), async move {
                    let saved = authed
                        .try_run_saying(
                            "undo",
                            |e| e.user_message_or(UNDO_FAILED),
                            |c, s| async move {
                                c.update_deck_card(deck_id, new_id, &request, &s).await
                            },
                        )
                        .await;
                    if saved.is_ok() {
                        toast.info(message, quick);
                    } else {
                        // The printing the server still holds comes back on the row.
                        if let Some((card, finish)) = shown.filter(|_| mounted.get())
                            && let Some(e) = entries
                                .write()
                                .iter_mut()
                                .find(|e| e.deck_card.scryfall_data_id == old_id)
                        {
                            e.card = card;
                            e.deck_card.scryfall_data_id = new_id;
                            e.deck_card.finish = finish;
                        }
                        put_back();
                    }
                });
            }
            UndoAction::CommandZonePrintingChanged {
                slot,
                old_card,
                new_id,
            } => {
                let old_id = old_card.scryfall_data.id;
                components::deck_cursor::follow_card(new_id, old_id);
                let shown = zone.write().slot_mut(slot).replace(*old_card);
                let request = slot.update_request(Some(old_id));
                spawn_deck_write(deck_id, Uuid::new_v4(), async move {
                    let saved = authed
                        .try_run_saying("undo", |e| e.user_message_or(UNDO_FAILED), |c, s| async move {
                            c.update_deck_profile(deck_id, &request, &s).await
                        })
                        .await;
                    if saved.is_ok() {
                        toast.info(message, quick);
                    } else {
                        if mounted.get() {
                            *zone.write().slot_mut(slot) = shown;
                        }
                        put_back();
                    }
                });
            }
        }
    });

    let reset_filter = use_callback(move |()| {
        let blank = draft::plain_reset(&filter.peek());
        filter.set(blank);
        selected.set(None);
    });

    // == the rows as they list, top to bottom ==
    let listing = use_memo(move || {
        let applied = filter.read().clone();
        let token_cards = if show_tokens() && !flagged_only() {
            tokens().unwrap_or_default()
        } else {
            Vec::new()
        };
        list_rows(
            &display.read(),
            &meta.read(),
            token_cards,
            &applied,
            boards(),
            show_zone(),
        )
    });

    let navigator = use_navigator();
    // Shift+H opens the shortcuts sheet with this screen's keys.
    use_offer_shortcuts(ShortcutsScreen::DeckCards);
    // `p`, `i`, `v`, `d`, `m`, `s`, Shift+S, `-` and `+` act on the card under the cursor, else
    // the open one, as its own buttons and a click on it do; `u` undoes, as the dock's Undo does.
    use_deck_hover_keys(DeckHoverKeys {
        row_of: Callback::new(move |id: Uuid| {
            let row = listing
                .peek()
                .rows
                .iter()
                .find(|r| r.card.scryfall_data.id == id)
                .cloned()?;
            let board = match row.kind {
                RowKind::Board(board) => board,
                RowKind::Main { .. } | RowKind::Zone(_) | RowKind::Token => {
                    board_of(&meta.peek(), id)
                }
            };
            Some((row, board))
        }),
        faces,
        details: stack_details,
        actions: Some(DeckEditActions {
            change_quantity,
            move_to_board,
            toggle_mvp,
            toggle_flag,
        }),
        on_printing: Callback::new(move |picked: (Card, Option<Slot>)| {
            printing.set(Some(picked));
            printing_open.set(true);
        }),
        on_image: Callback::new(move |shown: (ScryfallData, usize)| {
            if let Some(CardOverlays { mut preview, .. }) = overlays {
                preview.set(Some(shown));
            }
        }),
        other_keys: Some(Callback::new(move |key: String| {
            if shortcuts::undo_letter(&key) {
                apply_undo.call(());
                return;
            }
            // `a`, `r` and `e` go where the dock's Add, Remove and Edit buttons go.
            if let Some(action) = shortcuts::deck_action_key(&key) {
                navigator.push(match action {
                    DeckAction::AddCards => Route::AddDeckCard { deck_id },
                    DeckAction::RemoveCards => Route::RemoveDeckCard { deck_id },
                    DeckAction::EditDeck => Route::EditDeck { deck_id },
                });
                return;
            }
            match screen_key(&key) {
                Some(ScreenKey::QuickAdd) => focus_by_id(QUICK_ADD_ID),
                Some(ScreenKey::Filter) => {
                    let mut filter_open = filter_open;
                    filter_open.set(true);
                }
                Some(ScreenKey::FilterByName) => components::open_at_name(filter_open),
                None => {}
            }
        })),
        on_send: None,
    });
    use_undo_key(Callback::new(move |()| apply_undo.call(())));

    Editor {
        deck,
        entries,
        zone,
        profile,
        loaded,
        tokens,
        filter,
        group_by,
        boards,
        show_tokens,
        show_zone,
        flagged_only,
        flagged,
        show_art,
        collapsed,
        selected,
        face,
        faces,
        printing,
        printing_open,
        filter_open,
        hint_open,
        listing,
        meta,
        change_quantity,
        move_to_board,
        toggle_mvp,
        toggle_flag,
        save_printing,
        apply_undo,
        reset_filter,
        reload,
    }
}

/// The deck's edits as the shared deck cards view takes them.
impl Editor {
    /// The quantity, board and star edits.
    pub(crate) fn edit_actions(&self) -> DeckEditActions {
        DeckEditActions {
            change_quantity: self.change_quantity,
            move_to_board: self.move_to_board,
            toggle_mvp: self.toggle_mvp,
            toggle_flag: self.toggle_flag,
        }
    }
}

/// The deck cards' host buttons: the screen's image preview and view-only printings
/// ([`CardOverlays`]), `ed`'s own printings sheet, and the Oracle tags' descriptions and examples
/// where the screen provides them. Call after the screen provides those contexts.
pub(crate) fn use_deck_row_host(ed: &Editor) -> DeckRowHost {
    let overlays = try_use_context::<CardOverlays>();
    let describe_tag = try_use_context::<OtagDescribe>().map(|d| d.0);
    let on_examples = try_use_context::<OtagExamplesOpen>().map(|e| e.0);
    let Editor {
        mut printing,
        mut printing_open,
        ..
    } = *ed;
    let on_printing = use_callback(move |(card, slot): (Card, Option<Slot>)| {
        printing.set(Some((card, slot)));
        printing_open.set(true);
    });
    let on_image = use_callback(move |(sd, face): (ScryfallData, usize)| {
        if let Some(CardOverlays { mut preview, .. }) = overlays {
            preview.set(Some((sd, face)));
        }
    });
    let on_view_printing = use_callback(move |card: Card| {
        if let Some(CardOverlays { printing, .. }) = overlays {
            let mut printing = printing;
            printing.set(Some(card));
        }
    });
    DeckRowHost {
        on_image: overlays.is_some().then_some(on_image),
        on_printing: Some(on_printing),
        on_view_printing: overlays.is_some().then_some(on_view_printing),
        describe_tag,
        on_examples,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stacks' drawer is outside what settles, so its buttons only slide the cards below
    /// when the change starts the watch, before the card goes.
    #[test]
    fn a_removal_and_a_board_move_start_the_settle_before_the_card_goes() {
        let source = include_str!("editor.rs");
        for (from, change) in [
            ("let change_quantity = use_callback", ".retain(|e|"),
            (
                "let move_card = use_callback",
                "set_board(target, if unstars",
            ),
        ] {
            let (_, body) = source.split_once(from).expect("the edit");
            let (before, _) = body.split_once(change).expect("the change");
            assert!(before.contains("components::settle::watch();"), "{from}");
        }
    }

    /// A reload unmounts nothing, so a tap still waiting for more goes out with the page.
    #[test]
    fn a_waiting_quantity_change_has_a_request_for_a_closing_page() {
        let client = ZwipeClient::new("http://localhost:1/".parse().expect("a url"));
        let session = crate::test_fixtures::session();
        let (deck, card) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let request = |current, delta| {
            let mut bursts = Bursts::default();
            bursts.tap(card, current, delta);
            let (id, burst) = bursts.drain().pop().expect("the waiting burst");
            burst_request(&client, &session, deck, id, burst)
        };
        let removal = request(1, -1).expect("a removal is sent");
        assert_eq!(removal.method(), "DELETE");
        assert!(removal.url().path().ends_with(&card.to_string()));
        let fewer = request(3, -1).expect("a change is sent");
        assert_eq!(fewer.method(), "PATCH");
        let body = fewer.body().and_then(reqwest::Body::as_bytes);
        let body = String::from_utf8_lossy(body.expect("a body"));
        assert!(body.contains("\"quantity\":2"), "{body}");
        assert!(request(3, 0).is_none(), "taps that cancel out send nothing");
    }

    /// An undo waits behind the card's earlier save, so one still out goes with a closing page.
    #[test]
    fn an_undo_still_out_has_a_request_for_a_closing_page() {
        let client = ZwipeClient::new("http://localhost:1/".parse().expect("a url"));
        let session = crate::test_fixtures::session();
        let (deck, id) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let card: zwipe_core::domain::card::Card = serde_json::from_str(include_str!(
            "../../../../../../../zwipe-ui/src/test_support/card.json"
        ))
        .unwrap();
        let burst = |current, delta| {
            let mut bursts = Bursts::default();
            bursts.tap(id, current, delta);
            bursts.drain().pop().map(|(_, burst)| burst)
        };
        let undone = undo_request(&client, &session, deck, id, None, None).expect("a delete");
        assert_eq!(undone.method(), "DELETE");
        assert!(undone.url().path().ends_with(&id.to_string()));
        assert_eq!(
            undone.url().query(),
            Some(zwipe_core::http::contracts::deck_card::UNDO_QUERY)
        );

        let back = |burst| {
            let added = HttpCreateDeckCard::new(&card.scryfall_data, 2, None);
            undo_request(&client, &session, deck, id, Some(added), burst)
        };
        let body = |request: reqwest::Request| {
            assert_eq!(request.method(), "POST");
            let bytes = request.body().and_then(reqwest::Body::as_bytes);
            String::from_utf8_lossy(bytes.expect("a body")).into_owned()
        };
        let plain = body(back(None).expect("an add"));
        assert!(plain.contains("\"quantity\":2"), "{plain}");
        let raised = body(back(burst(2, 1)).expect("an add"));
        assert!(raised.contains("\"quantity\":3"), "{raised}");
        assert!(back(burst(1, -1)).is_none(), "removed again, it stays gone");
    }

    /// A last copy's row leaves the entries before its write is refused (QW466).
    #[test]
    fn a_removed_card_still_gives_its_name_to_a_refusal() {
        let card: zwipe_core::domain::card::Card = serde_json::from_str(include_str!(
            "../../../../../../../zwipe-ui/src/test_support/card.json"
        ))
        .unwrap();
        let (id, name) = (card.scryfall_data.id, card.scryfall_data.name.clone());
        let row = DeckEntry {
            deck_card: zwipe_core::domain::deck::DeckCard {
                deck_id: Uuid::from_u128(1),
                scryfall_data_id: id,
                oracle_id: Uuid::from_u128(2),
                quantity: Quantity::new(1).unwrap(),
                board: Board::default(),
                mvp_at: None,
                flagged: false,
                finish: zwipe_core::domain::card::card_finish::CardFinish::Nonfoil,
            },
            card,
        };
        assert_ne!(name, "");
        assert_eq!(card_name(&[], Some(&row), id), name);
        assert_eq!(card_name(std::slice::from_ref(&row), None, id), name);
    }

    /// A count, a star and an add back name the same card by different rows or printings, so they
    /// share a line only by its oracle id.
    #[test]
    fn a_card_s_line_is_the_same_on_every_printing() {
        let card: zwipe_core::domain::card::Card = serde_json::from_str(include_str!(
            "../../../../../../../zwipe-ui/src/test_support/card.json"
        ))
        .unwrap();
        let oracle = Uuid::from_u128(9);
        let printing = |id: u128| DeckEntry {
            deck_card: zwipe_core::domain::deck::DeckCard {
                deck_id: Uuid::from_u128(1),
                scryfall_data_id: Uuid::from_u128(id),
                oracle_id: oracle,
                quantity: Quantity::new(1).unwrap(),
                board: Board::default(),
                mvp_at: None,
                flagged: false,
                finish: CardFinish::Nonfoil,
            },
            card: card.clone(),
        };
        let (old, new) = (printing(2), printing(3));
        assert_eq!(
            lane_of(std::slice::from_ref(&old), None, Uuid::from_u128(2)),
            oracle
        );
        assert_eq!(lane_of(&[old], Some(&new), Uuid::from_u128(3)), oracle);
        let unknown = Uuid::from_u128(4);
        assert_eq!(lane_of(&[], None, unknown), unknown);
    }

    /// A write answers after its editor has gone, as when Decks is pressed right after One more.
    #[test]
    fn a_burst_settles_after_its_editor_has_gone() {
        type Held = std::rc::Rc<std::cell::Cell<Option<Signal<Bursts>>>>;
        #[component]
        fn EditorStandIn() -> Element {
            let bursts = use_signal(Bursts::default);
            use_context::<Held>().set(Some(bursts));
            rsx! {}
        }
        #[component]
        fn Page() -> Element {
            let open = dioxus::core::generation() == 0;
            rsx! {
                if open {
                    EditorStandIn {}
                }
            }
        }
        let held = Held::default();
        let mut dom = VirtualDom::new(Page).with_root_context(std::rc::Rc::clone(&held));
        dom.rebuild_in_place();
        let bursts = held.get().expect("the editor's bursts");
        let logged = Logged::after_tap(None, 1, 1);
        let burst = Burst {
            baseline: 1,
            delta: 1,
            generation: 1,
            logged,
        };
        dom.mark_dirty(ScopeId::APP);
        dom.render_immediate(&mut dioxus::core::NoOpMutations);
        dom.in_runtime(|| {
            assert!(bursts.try_peek().is_err(), "the editor has gone");
            assert_eq!(settle_burst(bursts, Uuid::from_u128(2), burst), logged);
        });
    }

    #[test]
    fn q_focuses_quick_add_and_f_and_slash_open_the_filter_while_shift_f_is_left_to_flag() {
        assert_eq!(screen_key("q"), Some(ScreenKey::QuickAdd));
        assert_eq!(screen_key("/"), Some(ScreenKey::FilterByName));
        assert_eq!(screen_key("f"), Some(ScreenKey::Filter));
        assert_eq!(
            screen_key("F"),
            None,
            "Shift+F flags the card on the owner's page"
        );
        for byte in b' '..=b'~' {
            let key = char::from(byte).to_string();
            if key == "F" {
                continue;
            }
            assert_eq!(
                screen_key(&key) == Some(ScreenKey::Filter),
                shortcuts::card_key(&key) == Some(CardKey::Filter),
                "{key}"
            );
            assert_eq!(
                screen_key(&key) == Some(ScreenKey::FilterByName),
                shortcuts::card_key(&key) == Some(CardKey::FilterByName),
                "{key}"
            );
        }
    }
}
