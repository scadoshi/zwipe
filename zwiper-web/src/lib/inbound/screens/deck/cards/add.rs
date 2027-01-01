//! Add cards: swipe search results or the maybeboard into the deck.
//!
//! Right adds a copy to the main deck, left skips the card for a week, up
//! sends it to the maybeboard and down undoes, by drag, the arrow keys or
//! the four buttons under the card. On a wide window the card's details sit
//! beside it, and the filter opens as the drawer from the funnel;
//! below that it is a side panel behind `Filter`. Ctrl+Z also undoes, F
//! flips the card, P opens its printings and R is `Refresh`.
//!
//! What the screen knows and does is `zwipe_ui::screens::add_cards`, the model the app drives too;
//! this file draws its state, performs its effects and keeps the gestures, keys, image easing and
//! the sheets. Leaving parks the search stack and the filters in the root stores, so coming back
//! to the same deck resumes where swiping stopped, and a write still out when the screen goes
//! lands in the model and records its undo entry.

use std::collections::{HashMap, HashSet};
use std::future::Future;

use components::icons::{BoltIcon, DockIcon, REFRESH};
use components::keys::{use_page_keys_through, use_undo_key};
use components::swipe_stack::{
    self, Swipe, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::{
    CardGhost, DeckDrawerSheet, DeckOpener, DockButtonGhost, DockEye, DockFilter, FromRow, Mounted,
    PileEnd, PrintingsFace, RootModel, ScreenLoadFailed, TOAST_NORMAL, next_card_face,
    open_on_shown_face, reset_image_ease, spawn_write_in_order, use_back_online, use_details_eye,
    use_mounted,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{ToastOptions, Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::domain::deck::Board;
use zwipe_core::http::contracts::card::UniversesBeyond;
use zwipe_ui::filter::draft::{self, ResetRule, SheetConfig};
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::add_cards::{
    self, Action, DeckFailure, Destination, Effect, Pile, Reversal, Source, State,
};
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::stack;
use zwipe_ui::stores::filters::FilterScope;
use zwipe_ui::stores::undo;
use zwipe_ui::telemetry::SharedUsageBuffer;
use zwipe_ui::telemetry::vocabulary::{DeckScreen, Screen};
use zwipe_ui::timing::PILE_REVEAL_FALLBACK;
use zwipe_ui::write_repeat::{self, WriteKey, Written};

use super::{SwipeDeckDrawer, SwipeDetails, confirm_out_loud, use_deck_drawer_place};
use crate::inbound::card_filter::CardFilterPanel;
use crate::inbound::card_stores::CardStores;
use crate::inbound::cards::card_info::{
    CardDetailsSheet, DETAILS_DRAWER_CLASS, THROUGH_DRAWER_KEYS,
};
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::swipe_confirm::{SwipeConfirm, use_swipe_confirm};
use crate::inbound::cards::swipe_screen::{SwipeBottomRow, SwipeScreenBody};
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::one_time_hint::{AddCardsHintDialog, open_and_record_hint};
use crate::inbound::chrome::shortcuts::{self, ADD_LABELS, Shortcut, ShortcutsScreen, SwipeLabels};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::screens::not_found::{DeckMissing, deck_missing};
use crate::inbound::session::ensure_fresh::ensure_fresh;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;
use crate::outbound::timer;

/// The swipe directions the Search pile takes.
const ALL_SWIPES: [Swipe; 4] = [Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down];

/// The swipe directions the maybeboard pile takes: no up, its cards are there already.
const MAYBEBOARD_SWIPES: [Swipe; 3] = [Swipe::Left, Swipe::Right, Swipe::Down];

/// The screen's model with the handles that perform its effects. `Copy`, so every handler and
/// task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    root: RootModel<State>,
    /// Whether this screen is still up: once it goes, only the effects a landing write needs run.
    mounted: Mounted,
    deck_id: Uuid,
    navigator: Navigator,
    toasts: Toasts,
    confirm: SwipeConfirm,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    usage: Signal<SharedUsageBuffer>,
    stores: CardStores,
    /// The filter the panel edits; the model takes it on every rerun.
    filter: Signal<CardQueryBuilder>,
    /// The side the Search card on top enters from after an undo, until the stack says it is in.
    search_entering: Signal<Option<stack::Direction>>,
    /// The same for the maybeboard pile.
    maybeboard_entering: Signal<Option<stack::Direction>>,
    hint_open: Signal<bool>,
    /// Whether the server has no such deck, which the screen then says in place of the swipes.
    missing: Signal<bool>,
    /// Why the deck failed to load, until the screen says it or a toast does.
    deck_error: Signal<Option<ClientError>>,
    /// Whether the Deck drawer is on screen, open or as the page's column.
    drawer_shows: Memo<bool>,
    /// The cards whose undone add has landed and whose delete is out.
    undone_out: Signal<HashSet<Uuid>>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.root.model;
        let effects = model.write().update(action);
        for effect in effects {
            if self.mounted.get() || outlives_screen(&effect) {
                self.perform(effect);
            }
        }
        if self.mounted.get() {
            self.settle_deck_error();
        }
    }

    /// Toasts a failed deck load where nothing on the screen says it, once a search still out has
    /// answered.
    fn settle_deck_error(self) {
        let mut held = self.deck_error;
        if held.peek().is_none() {
            return;
        }
        let failure = self
            .root
            .model
            .peek()
            // Read, since peeking a memo gives its last value without running it again.
            .deck_failure(*self.drawer_shows.read());
        if failure == DeckFailure::Waiting {
            return;
        }
        let error = held.write().take();
        if let Some(e) = error.filter(|_| failure == DeckFailure::Unsaid) {
            self.authed.toast_failed(&e, None);
        }
    }

    /// Runs `write` and hands its answer to the model, even once the screen has gone; keyed by
    /// deck and card when it must reach the server after the card's earlier writes.
    fn write(self, key: Option<(Uuid, Uuid)>, write: impl Future<Output = Action> + 'static) {
        self.root
            .write(key, async move { self.dispatch(write.await) });
    }

    /// Parks the filter under the live source and the served search stack, then lets the model go
    /// once no write is out.
    fn leave(self) {
        let CardStores {
            mut filters,
            mut stacks,
            ..
        } = self.stores;
        if let Ok(applied) = self.filter.try_peek() {
            filters.write().park(
                scope(self.root.model.peek().source()),
                self.deck_id,
                applied.clone(),
            );
        }
        if let Some(seeded) = self.root.model.peek().seeded() {
            filters.write().park_seeded(self.deck_id, seeded.clone());
        }
        if let Some(parked) = self.root.model.peek().parked() {
            stacks.write().park(self.deck_id, parked);
        }
        self.root.leave();
    }

    /// The entrance signal for `pile`.
    fn entering(self, pile: Source) -> Signal<Option<stack::Direction>> {
        match pile {
            Source::Search => self.search_entering,
            Source::Maybeboard => self.maybeboard_entering,
        }
    }

    /// Takes back the counts an undone swipe on `pile` made, which left by `from`, while they
    /// still wait to flush; only Search swipes made a signal.
    fn take_back(self, pile: Source, from: stack::Direction) {
        let usage = self.usage.peek();
        usage.take_back_swipe(from.into());
        if pile == Source::Search {
            let card = self
                .root
                .model
                .peek()
                .current()
                .and_then(|c| c.scryfall_data.oracle_id);
            usage.take_back_signal(self.deck_id, card, from.into());
        }
    }

    /// Performs one effect, feeding any answer back through [`Self::dispatch`].
    #[expect(
        clippy::too_many_lines,
        reason = "a flat dispatch with one short arm per effect; the work lives in the methods it calls"
    )]
    fn perform(self, effect: Effect) {
        let Self {
            deck_id,
            navigator,
            toasts,
            confirm,
            usage,
            stores,
            mut filter,
            ..
        } = self;
        let CardStores {
            mut filters,
            mut undo,
            ..
        } = stores;
        match effect {
            Effect::OfferHint(hint) => {
                open_and_record_hint(hint, self.session, self.client, self.hint_open);
            }
            Effect::FetchDeck { ticket, deck_id }
            | Effect::RefreshMaybeboard { ticket, deck_id } => {
                self.fetch_deck(ticket, deck_id);
            }
            Effect::Search {
                ticket,
                deck_id,
                query,
            } => self.search(ticket, deck_id, query),
            Effect::LoadMore {
                ticket,
                deck_id,
                query,
            } => self.load_more(ticket, deck_id, query),
            Effect::SkipCard {
                ticket,
                deck_id,
                oracle_id,
                card_name,
            } => self.skip_card(ticket, deck_id, oracle_id, &card_name),
            Effect::UnskipCard { deck_id, oracle_id } => self.unskip_card(deck_id, oracle_id),
            Effect::AddCard {
                ticket,
                deck_id,
                card,
                board,
            } => self.add_card(ticket, deck_id, &card, board),
            Effect::DeleteUndoneAdd { deck_id, card_id } => {
                self.delete_undone_add(deck_id, card_id);
            }
            Effect::PromoteCard {
                ticket,
                deck_id,
                card_id,
            } => self.promote_card(ticket, deck_id, card_id),
            Effect::TakeUndo {
                ticket,
                deck_id,
                claim,
            } => {
                let taken = undo.write().take_newest(deck_id, |a| claim.matches(a));
                self.dispatch(Action::Taken { ticket, taken });
            }
            Effect::UndoAdd {
                ticket,
                deck_id,
                card_id,
                ..
            } => self.undo_add(ticket, deck_id, card_id),
            Effect::UndoPromote {
                ticket,
                deck_id,
                card_id,
            } => self.undo_promote(ticket, deck_id, card_id),
            Effect::RecordUndo { deck_id, action } => undo.write().push(deck_id, action),
            Effect::Enter { pile, from } => {
                self.take_back(pile, from);
                self.entering(pile).set(Some(from));
            }
            Effect::StopEnter(pile) => self.entering(pile).set(None),
            Effect::SetFilter(next) => filter.set(next),
            Effect::Rerun => {
                let applied = filter.peek().clone();
                self.dispatch(Action::Filter(applied));
            }
            Effect::ParkFilter { source, filter } => {
                filters.write().park(scope(source), deck_id, filter);
            }
            Effect::EaseImages => reset_image_ease(),
            Effect::PileEnd {
                deck_id,
                kind,
                synergy,
            } => usage.peek().record_pile_end(deck_id, kind, synergy),
            Effect::Navigate(Destination::Previous) | Effect::Replace(Destination::Previous) => {
                navigator.go_back();
            }
            Effect::Navigate(Destination::DeckList) | Effect::Replace(Destination::DeckList) => {
                navigator.replace(Route::DeckList {});
            }
            Effect::Toast(raised) => toast::raise(toasts, &raised),
            Effect::Confirm(said) => confirm_out_loud(confirm, &said),
            Effect::Quiet(said) => confirm.say_as(&said.text, said.chip),
        }
    }

    /// Fetches the deck, for its context or its maybeboard. A deck the server doesn't have shows
    /// on the screen. Any other failure toasts once a deck is in; before that,
    /// [`Self::settle_deck_error`] sees to it.
    fn fetch_deck(self, ticket: Ticket, deck_id: Uuid) {
        let authed = self.authed;
        let mut missing = self.missing;
        let mut deck_error = self.deck_error;
        let first = !self.root.model.peek().is_deck_loaded();
        let said = if first {
            |_: &ClientError| true
        } else {
            deck_missing
        };
        spawn(async move {
            // This deck's writes out land first, so the reply holds them, unless one stalls.
            components::writes_settled(deck_id, timer::sleep(components::SETTLE_WAIT)).await;
            let deck = authed
                .try_run_on_page("load_deck_context", said, |c, s| async move {
                    c.fetch_deck(deck_id, &s).await
                })
                .await;
            self.dispatch(match deck {
                Ok(deck) => Action::DeckLoaded {
                    ticket,
                    deck: Box::new(deck),
                },
                Err(e) => {
                    if deck_missing(&e) {
                        missing.set(true);
                    } else if first {
                        deck_error.set(Some(e));
                    }
                    Action::Failed { ticket }
                }
            });
        });
    }

    /// Searches from the top, flushing buffered usage first, which feeds synergy ordering. The
    /// pile says a failure in place of its cards.
    fn search(self, ticket: Ticket, deck_id: Uuid, query: CardQuery) {
        let Self {
            authed,
            session,
            client,
            usage,
            ..
        } = self;
        spawn(async move {
            telemetry::flush_once(usage, session, client).await;
            let call = |c: ZwipeClient, s: Session| async move {
                c.search_deck_cards(deck_id, &query, UniversesBeyond::FollowSetting, &s)
                    .await
            };
            let reply = authed.try_run_on_page("search_cards", |_| true, call).await;
            self.dispatch(match reply {
                Ok(page) => Action::Searched { ticket, page },
                Err(_) => Action::Failed { ticket },
            });
        });
    }

    /// Fetches the next page.
    fn load_more(self, ticket: Ticket, deck_id: Uuid, query: CardQuery) {
        let authed = self.authed;
        spawn(async move {
            let reply = authed
                .try_run("load_more", |c, s| async move {
                    c.search_deck_cards(deck_id, &query, UniversesBeyond::FollowSetting, &s)
                        .await
                })
                .await;
            self.dispatch(match reply {
                Ok(page) => Action::Searched { ticket, page },
                Err(_) => Action::Failed { ticket },
            });
        });
    }

    /// Posts a skip. The skip already shows, so only a refused one says anything: a toast naming
    /// the card, and the model puts the card back.
    fn skip_card(self, ticket: Ticket, deck_id: Uuid, oracle_id: Uuid, card_name: &str) {
        let Self { authed, toasts, .. } = self;
        let failed = add_cards::skip_failed(card_name);
        spawn_write_in_order(oracle_id, async move {
            let skipped = authed
                .run_quiet("skip_card", |c, s| async move {
                    c.skip_deck_card(deck_id, oracle_id, &s).await
                })
                .await;
            if skipped.is_none() {
                toasts.error(failed, ToastOptions::default().duration(TOAST_NORMAL));
            }
            // The root model doesn't count a skip out, so it may have gone with the screen.
            if self.mounted.get() {
                self.dispatch(match skipped {
                    Some(()) => Action::Landed { ticket },
                    None => Action::Failed { ticket },
                });
            }
        });
    }

    /// Deletes a skip.
    fn unskip_card(self, deck_id: Uuid, oracle_id: Uuid) {
        let authed = self.authed;
        spawn_write_in_order(oracle_id, async move {
            let unskipped = authed
                .try_run_saying(
                    "undo_skip",
                    |e| e.user_message_or(undo::UNDO_FAILED),
                    |c, s| async move { c.unskip_deck_card(deck_id, oracle_id, &s).await },
                )
                .await;
            // The root model doesn't count it out, so it may have gone with the screen.
            if self.mounted.get() {
                let skip = Reversal::Skip(oracle_id);
                self.dispatch(match unskipped {
                    Ok(()) => Action::Reversed(skip),
                    Err(_) => Action::ReversalRefused(skip),
                });
            }
        });
    }

    /// Deletes a card whose add was undone while it was out.
    fn delete_undone_add(self, deck_id: Uuid, card_id: Uuid) {
        let authed = self.authed;
        let mut undone_out = self.undone_out;
        if let Ok(mut out) = undone_out.try_write() {
            out.insert(card_id);
        }
        self.write(Some((deck_id, card_id)), async move {
            let deleted = authed
                .try_run_saying(
                    "undo_add",
                    |e| e.user_message_or(undo::UNDO_FAILED),
                    |c, s| async move { c.delete_undone_deck_card(deck_id, card_id, &s).await },
                )
                .await;
            if let Ok(mut out) = undone_out.try_write() {
                out.remove(&card_id);
            }
            let add = Reversal::Add(card_id);
            match deleted {
                Ok(()) => Action::Reversed(add),
                Err(_) => Action::ReversalRefused(add),
            }
        });
    }

    /// Hands the browser a delete for each undone add the server may still hold, as the page goes.
    #[cfg(target_arch = "wasm32")]
    fn send_undone(self) {
        let Some(session) = telemetry::usable(self.session.peek().clone(), chrono::Utc::now())
        else {
            return;
        };
        let mut cards = self.undone_out.peek().clone();
        cards.extend(self.root.model.peek().undone_adds_out());
        for card_id in cards {
            let request =
                self.client
                    .peek()
                    .delete_undone_deck_card_request(self.deck_id, card_id, &session);
            if let Ok(request) = request
                && let Err(e) = crate::outbound::leaving::fetch(&request)
            {
                tracing::warn!("an undone add not taken back on leaving: {e:?}");
            }
        }
    }

    /// Creates one copy of `card` on `board`.
    fn add_card(self, ticket: Ticket, deck_id: Uuid, card: &Card, board: Board) {
        let authed = self.authed;
        let request = add_cards::add_request(card, board);
        // Added again, the card stays: a page that goes now must not delete it.
        let mut undone_out = self.undone_out;
        undone_out.write().remove(&card.scryfall_data.id);
        let op = if board.is_maybeboard() {
            "add_maybeboard"
        } else {
            "add_card"
        };
        let card_id = card.scryfall_data.id;
        let key = WriteKey::add(deck_id, card_id);
        let sent = request.clone();
        let failed = add_cards::add_failed(&card.scryfall_data.name, board);
        self.write(Some((deck_id, card_id)), async move {
            let added = authed
                .run_add(op, key, deck_id, &sent, &failed, |c, s| async move {
                    c.create_deck_card(deck_id, &request, &s).await
                })
                .await;
            let deck_card = match added {
                Written::Done(deck_card) => Some(deck_card),
                // A lost earlier try added it: the deck holds the row that request made.
                Written::LandedEarlier => write_repeat::landed_deck_card(deck_id, &sent),
                Written::AlreadyIn => return Action::AlreadyIn { ticket },
                Written::Failed => None,
            };
            match deck_card {
                Some(deck_card) => Action::Added {
                    ticket,
                    deck_card: Box::new(deck_card),
                },
                None => Action::Failed { ticket },
            }
        });
    }

    /// Moves a maybeboard card to the deck.
    fn promote_card(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        let authed = self.authed;
        let request = add_cards::board_request(Board::Deck);
        self.write(Some((deck_id, card_id)), async move {
            let moved = authed
                .run("promote_maybeboard", |c, s| async move {
                    c.update_deck_card(deck_id, card_id, &request, &s).await
                })
                .await;
            match moved {
                Some(_) => Action::Landed { ticket },
                None => Action::Failed { ticket },
            }
        });
    }

    /// Undoes an add: deletes the card.
    fn undo_add(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        self.undo_write(
            ticket,
            (deck_id, card_id),
            async move |client: ZwipeClient, session| {
                client
                    .delete_undone_deck_card(deck_id, card_id, &session)
                    .await
            },
        );
    }

    /// Undoes a move to the deck: sends the card back to the maybeboard.
    fn undo_promote(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        self.undo_write(
            ticket,
            (deck_id, card_id),
            async move |client: ZwipeClient, session| {
                let back = add_cards::board_request(Board::Maybeboard);
                client
                    .update_deck_card(deck_id, card_id, &back, &session)
                    .await
                    .map(|_| ())
            },
        );
    }

    /// An undo's call: refreshes the session, then runs `call`. A refresh that fails toasts and
    /// answers [`Action::NotSent`]; a call that fails toasts the undo's own failure.
    fn undo_write<Fut>(
        self,
        ticket: Ticket,
        key: (Uuid, Uuid),
        call: impl FnOnce(ZwipeClient, Session) -> Fut + 'static,
    ) where
        Fut: Future<Output = Result<(), zwipe_client::ClientError>>,
    {
        let Self {
            toasts,
            session,
            client,
            ..
        } = self;
        self.write(Some(key), async move {
            let fresh = match ensure_fresh(session, client).await {
                Ok(fresh) => fresh,
                Err(e) => {
                    toasts.error(
                        components::carry_title(&e.to_user_message()),
                        ToastOptions::default(),
                    );
                    return Action::NotSent { ticket };
                }
            };
            let http = client.peek().clone();
            match call(http, fresh).await {
                Ok(()) => Action::Landed { ticket },
                Err(e) => {
                    tracing::warn!("undo failed: {e}");
                    toasts.error(
                        components::carry_title(undo::UNDO_FAILED),
                        ToastOptions::default(),
                    );
                    Action::Failed { ticket }
                }
            }
        });
    }
}

/// Whether `effect` still runs once the screen has gone: what a landing write needs to settle
/// with the undo log and the server. Everything the screen draws or fetches stops with it.
fn outlives_screen(effect: &Effect) -> bool {
    match effect {
        Effect::RecordUndo { .. }
        | Effect::TakeUndo { .. }
        | Effect::DeleteUndoneAdd { .. }
        | Effect::UndoAdd { .. }
        | Effect::UndoPromote { .. } => true,
        Effect::OfferHint(_)
        | Effect::FetchDeck { .. }
        | Effect::RefreshMaybeboard { .. }
        | Effect::Search { .. }
        | Effect::LoadMore { .. }
        | Effect::SkipCard { .. }
        | Effect::UnskipCard { .. }
        | Effect::AddCard { .. }
        | Effect::PromoteCard { .. }
        | Effect::Enter { .. }
        | Effect::StopEnter(_)
        | Effect::SetFilter(_)
        | Effect::Rerun
        | Effect::ParkFilter { .. }
        | Effect::EaseImages
        | Effect::PileEnd { .. }
        | Effect::Navigate(_)
        | Effect::Replace(_)
        | Effect::Toast(_)
        | Effect::Confirm(_)
        | Effect::Quiet(_) => false,
    }
}

/// The filter store scope each source remembers its filter under.
fn scope(source: Source) -> FilterScope {
    match source {
        Source::Search => FilterScope::AddSearch,
        Source::Maybeboard => FilterScope::AddMaybeboard,
    }
}

/// The Add cards screen for `deck_id`, mounted afresh for each deck.
///
/// Back or Forward between two decks' Add keeps the route and changes only `deck_id`. Keyed on
/// the deck, the second deck gets a screen and a model of its own; the first parks its stack as
/// it goes.
#[component]
pub fn AddDeckCard(deck_id: Uuid) -> Element {
    rsx! {
        components::Remount { id: "{deck_id}", AddDeckCardFor { deck_id } }
    }
}

/// [`AddDeckCard`] for one deck: every hook in it belongs to `deck_id`.
#[component]
fn AddDeckCardFor(deck_id: Uuid) -> Element {
    telemetry::use_telemetry_screen(Screen::Deck(DeckScreen::CardAdd));
    let stores: CardStores = use_context();
    let restored = use_hook(|| {
        stores
            .filters
            .peek()
            .restore(FilterScope::AddSearch, deck_id)
    });
    let filter = use_signal(|| restored.clone().unwrap_or_default());
    let usage = telemetry::use_usage();
    let (deck_column, deck_open) = use_deck_drawer_place();
    let driver = Driver {
        root: RootModel::use_new(move || {
            State::remembering(stores.filters.peek().restore_seeded(deck_id))
        }),
        mounted: use_mounted(),
        deck_id,
        navigator: use_navigator(),
        toasts: use_toast(),
        confirm: use_swipe_confirm("add"),
        authed: use_authed(),
        session: use_context(),
        client: use_context(),
        usage,
        stores,
        filter,
        search_entering: use_signal(|| None),
        maybeboard_entering: use_signal(|| None),
        hint_open: use_signal(|| false),
        missing: use_signal(|| false),
        deck_error: use_signal(|| None),
        drawer_shows: use_memo(use_reactive!(|deck_column| deck_column || deck_open())),
        undone_out: use_signal(HashSet::new),
    };
    use_hook(move || {
        let mut stacks = stores.stacks;
        let parked = stacks.write().take(deck_id).map(Box::new);
        driver.dispatch(Action::Load {
            deck_id,
            filter: restored,
            parked,
        });
    });
    // The filter is parked as it changes, under the live source, so a reload finds it.
    let live_source = use_memo(move || driver.root.model.read().source());
    let seeded = use_memo(move || driver.root.model.read().seeded().cloned());
    use_effect(move || {
        let source = live_source();
        let applied = filter.read().clone();
        let mut filters = stores.filters;
        let mut filters = filters.write();
        filters.park(scope(source), deck_id, applied);
        if let Some(seeded) = seeded() {
            filters.park_seeded(deck_id, seeded);
        }
    });
    use_drop(move || driver.leave());
    // A reload or a closed tab drops no component and never hears an add's answer, so the page
    // sends the undone adds' deletes as it goes. Sent twice, the second finds no card.
    #[cfg(target_arch = "wasm32")]
    use_hook(move || {
        std::rc::Rc::new(crate::outbound::leaving::on_leave(move || {
            driver.send_undone();
        }))
    });
    // A load that failed offline goes again once the connection is back.
    use_back_online(Callback::new(move |()| driver.dispatch(Action::Retry)));
    // Each deck card's image shines as its copy is.
    components::use_pile_finishes(move || {
        components::copy_finishes(driver.root.model.read().entries())
    });

    let show_details = use_signal(|| false);
    let eye = use_details_eye(show_details);
    // The face each card shows, the front where it has none: its stack image,
    // its pane and its drawer show it, and Flip, the image's flip and `v`
    // turn it.
    let mut faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let handed = try_use_context::<PrintingsFace>();
    let mut printing_open = use_signal(|| false);
    let mut filter_open = use_signal(|| false);
    let mut hint_open = driver.hint_open;
    let control = use_swipe_control();
    // The live pile's swipes and keys, for the stack, the dock and the shortcuts sheet (Shift+H)
    // alike: the maybeboard pile has no up swipe, no Printings and no Synergy, and Synergy needs
    // a commander.
    let (takes_up, on_search, shows_synergy) = {
        let state = driver.root.model.read();
        (
            state.takes_up(),
            state.source() == Source::Search,
            state.shows_synergy(),
        )
    };
    let pile_labels = SwipeLabels {
        synergy: shows_synergy,
        printings: on_search,
        ..ADD_LABELS
    };
    let (allowed, labels) = if takes_up {
        (ALL_SWIPES.to_vec(), pile_labels)
    } else {
        (MAYBEBOARD_SWIPES.to_vec(), pile_labels.without_up())
    };
    use_offer_shortcuts(ShortcutsScreen::Swipe(labels));

    // A new pile stays behind the ghost until its top card's image shows, or
    // until the fallback, so a stalled image never hides it.
    let revealing = driver.root.model.read().revealing();
    use_effect(use_reactive!(|revealing| {
        if let Some(ticket) = revealing {
            spawn(async move {
                timer::sleep(PILE_REVEAL_FALLBACK).await;
                driver.dispatch(Action::TopShown { ticket });
            });
        }
    }));

    let model = driver.root.model;
    let card_on_top = move || model.peek().current().is_some();
    use_swipe_keys_or_undo(
        control,
        ALL_SWIPES.to_vec(),
        Callback::new(move |()| card_on_top()),
        Callback::new(move |()| driver.dispatch(Action::Undo)),
    );
    use_undo_key(Callback::new(move |()| driver.dispatch(Action::Undo)));
    // Synergy on or off, from its dock button or `s`: only where the button shows.
    let toggle_synergy = move || {
        if model.peek().shows_synergy() {
            driver.dispatch(Action::ToggleSynergy);
        }
    };
    let send_to = try_use_context::<components::SendTo>();
    // The swipe screen's letter keys, each the same action as its dock
    // button; the swipes come through the swipe keys above. `v` also turns
    // the card from its open details drawer.
    use_page_keys_through(
        DETAILS_DRAWER_CLASS,
        &THROUGH_DRAWER_KEYS,
        Callback::new(
            move |key: String| match shortcuts::swipe_screen_shortcut(&key) {
                Some(Shortcut::Printings) => {
                    let card = model.peek().printing_card().map(|c| c.scryfall_data.id);
                    if let Some(id) = card {
                        open_on_shown_face(handed, faces, id, printing_open);
                    }
                }
                // As the details' Send to, on either pile.
                Some(Shortcut::SendTo) => {
                    let card = model.peek().current().cloned();
                    if let (Some(send_to), Some(card)) = (send_to, card) {
                        send_to.open_for(card);
                    }
                }
                // As the eye button, which is off while no card shows.
                Some(Shortcut::Details) => {
                    if card_on_top() {
                        eye.press();
                    }
                }
                Some(Shortcut::Image) => control.lift(),
                Some(Shortcut::Flip) => {
                    let Some(card) = model.peek().current().cloned() else {
                        return;
                    };
                    let id = card.scryfall_data.id;
                    let face = faces.peek().get(&id).copied().unwrap_or(0);
                    match next_card_face(&card, face) {
                        Some(next) => {
                            faces.write().insert(id, next);
                        }
                        // A meld half: the stack card's Meld.
                        None => swipe_stack::flip_top_card(),
                    }
                }
                Some(Shortcut::Filter) => filter_open.set(true),
                Some(Shortcut::FilterByName) => components::open_at_name(filter_open),
                Some(Shortcut::Refresh) => driver.dispatch(Action::Refresh),
                Some(Shortcut::Synergy) => toggle_synergy(),
                Some(Shortcut::Swipe(_)) | None => {}
            },
        ),
    );

    // A committed swipe: telemetry first, then the model.
    let on_swipe = move |(swipe, card): (Swipe, Card)| {
        usage.peek().record_swipe(swipe.into());
        let side = swipe.exit();
        if side.is_some() && model.peek().source() == Source::Search {
            usage
                .peek()
                .record_signal(deck_id, card.scryfall_data.oracle_id, swipe.into());
        }
        driver.dispatch(side.map_or(Action::Undo, Action::Swipe));
    };

    let deck_drawer = use_memo(move || driver.root.model.read().drawer());
    let state = model.read();
    let at = state.source();
    let pile = state.pile();
    let current = state.current().cloned();
    let next = state.next().cloned();
    let has_current = current.is_some();
    let window = state.window().to_vec();
    let ctx = state.filter_context(&filter.read());
    let dot = state.shows_dot(&filter.read());
    let filter_on = state.filter_on(&filter.read());
    let synergy_on = filter.read().synergy();
    let deck_loading = state.deck_loading();
    let deck_button = state.deck_button();
    let synergy_button = state.synergy_button();
    let deck_failed = state.deck_failed();
    let deck_retry =
        deck_failed.then(|| EventHandler::new(move |()| driver.dispatch(Action::Retry)));
    // Until a card shows the stats and details hold their ghosts, so the page keeps its layout:
    // while the deck or a pile loads, and past the pile's last card.
    let panes_ghost =
        matches!(pile, Pile::Loading | Pile::End) || (deck_loading && !state.load_failed());
    let panel_config = SheetConfig {
        show_format: true,
        validate: state.validates_apply(),
        deck_format: state.sheet_deck_format(),
        reset: match at {
            Source::Search => ResetRule::AddSearch(ctx),
            Source::Maybeboard => ResetRule::AddMaybeboard,
        },
        ..SheetConfig::default()
    };
    let ghost_note = state.ghost_note();
    let apply_filter = move |applied: CardQueryBuilder| {
        let mut filter = filter;
        filter.set(applied.clone());
        driver.dispatch(Action::Filter(applied));
    };
    // The filter Reset would leave: what the dock's x applies, and the way back from a filter that
    // matched nothing.
    let cleared = draft::cleared(&panel_config.reset, &filter.read());
    let cleared_on_empty = cleared
        .clone()
        .filter(|_| ghost_note == Some(stack::NO_CARDS_MATCH));
    let ghost_detail = state.ghost_synergy_note();
    let end_spans = state.end_spans();
    let load_failure = state.load_failure();
    let load_failed = load_failure.is_some();
    let shows_synergy = state.shows_synergy();
    let can_undo = state.can_undo();
    let fill = deck_drawer.read().as_ref().and_then(|d| d.fill);
    // Until the deck and the first pile land, with no swipe yet to take back, the From row and
    // the docks are ghosts too.
    let ghost = !load_failed && !can_undo && (deck_loading || pile == Pile::Loading);
    drop(state);
    let entering = driver.entering(at)();
    let buttons = labels.buttons();
    if (driver.missing)() {
        return rsx! {
            DeckMissing {}
        };
    }

    rsx! {
        ScreenFrame {
            title: add_cards::TITLE,
            titled: deck_column,
            on_hint: move |()| hint_open.set(true),
            SwipeScreenBody {
                // From and a chip per source on their own line above the card, the current one
                // picked.
                top: rsx! {
                        FromRow {
                            picked: at,
                            on_pick: move |source: Source| {
                                let remembered = stores.filters.peek().restore(scope(source), deck_id);
                                driver.dispatch(Action::PickSource { source, remembered });
                            },
                            said: driver.confirm.said(),
                            // The last card's Added or Skipped shows beside the empty card's own line.
                            at_end: false,
                            loading: ghost,
                        }
                },
                card: rsx! {
                        if pile == Pile::Cards || revealing.is_some() {
                            // While the pile reveals, the stack holds its own
                            // ghost, in the top card's box, and loads its
                            // images hidden; after, it holds the ghost until
                            // the top card's image is in and painted.
                            div { class: if revealing.is_some() { "swipe-reveal revealing" } else { "swipe-reveal" },
                                SwipeStack {
                                    cards: window,
                                    allowed,
                                    control,
                                    entering,
                                    on_entered: move |()| driver.entering(at).set(None),
                                    on_swipe,
                                    on_top_shown: move |()| {
                                        if let Some(ticket) = revealing {
                                            driver.dispatch(Action::TopShown { ticket });
                                        }
                                    },
                                    ghost: true,
                                    hold: revealing.is_some(),
                                    faces,
                                }
                            }
                        } else if pile == Pile::End {
                            PileEnd { on_back: move |()| driver.dispatch(Action::Undo), CardGhost { spans: end_spans } }
                        } else if pile == Pile::Loading {
                            CardGhost {}
                        } else if let Some(message) = load_failure {
                            ScreenLoadFailed { message, on_retry: move |()| driver.dispatch(Action::Retry) }
                        } else {
                            CardGhost {
                                note: ghost_note.map(str::to_owned),
                                detail: ghost_detail.map(str::to_owned),
                                spans: end_spans,
                                on_clear: cleared_on_empty.map(|reset| EventHandler::new(move |()| apply_filter(reset.clone()))),
                            }
                        }
                },
                if deck_column {
                    SwipeDeckDrawer { drawer: deck_drawer, on_retry: deck_retry.filter(|_| !load_failed), failed: deck_failed }
                }
                SwipeDetails {
                    card: current.clone(),
                    next,
                    faces,
                    on_image: move |()| control.lift(),
                    on_printings: (at == Source::Search).then(|| EventHandler::new(move |()| printing_open.set(true))),
                    loading: panes_ghost,
                }
            }
            // The bottom row: the action dock (synergy, filter, refresh, card
            // details, the deck's count) at the right. Back is the header's
            // arrow.
            SwipeBottomRow {
                SwipeDock {
                    control,
                    buttons,
                    card_on_top: has_current,
                    can_undo,
                    ghost,
                    on_undo: move |()| driver.dispatch(Action::Undo),
                    div { class: "action-dock",
                        // Synergy on or off: constrains the stack to the commander's
                        // synergy pool, then sorts within it. Lit while on. Until the
                        // deck lands its slot ghosts, so the dock doesn't widen.
                        if at == Source::Search && (deck_loading || (ghost && shows_synergy)) {
                            DockButtonGhost {}
                        } else if shows_synergy {
                            button {
                                class: if synergy_on { "action-dock-btn action-dock-on" } else { "action-dock-btn" },
                                "aria-label": add_cards::SYNERGY,
                                "aria-pressed": "{synergy_on}",
                                onclick: move |_| toggle_synergy(),
                                BoltIcon {}
                            }
                        }
                        DockFilter {
                            label: add_cards::FILTER,
                            dot,
                            active: filter_on,
                            ghost,
                            onclick: move |()| filter_open.set(true),
                            on_reset: move |()| {
                                if let Some(reset) = cleared.clone() {
                                    apply_filter(reset);
                                }
                            },
                        }
                        if ghost {
                            DockButtonGhost {}
                        } else {
                            button {
                                class: "action-dock-btn",
                                "aria-label": add_cards::REFRESH,
                                onclick: move |_| driver.dispatch(Action::Refresh),
                                DockIcon { path: REFRESH }
                            }
                        }
                        DockEye { eye, disabled: !has_current, ghost }
                        if !deck_column {
                            DeckOpener { fill, loading: deck_loading || ghost, open: deck_open }
                        }
                    }
                }
            }
        }
        if let Some(card) = current {
            {
                let id = card.scryfall_data.id;
                let face = faces.read().get(&id).copied().unwrap_or(0);
                let on_face_change = move |next: usize| {
                    faces.write().insert(id, next);
                };
                rsx! {
                    if at == Source::Search {
                        CardDetailsSheet {
                            on_image: move |_| control.lift(),
                            open: show_details,
                            card: card.clone(),
                            on_printings: move |()| printing_open.set(true),
                            face,
                            on_face_change,
                        }
                    } else {
                        CardDetailsSheet {
                            on_image: move |_| control.lift(),
                            open: show_details,
                            card: card.clone(),
                            face,
                            on_face_change,
                        }
                    }
                }
            }
            if at == Source::Search {
                PrintingSheet {
                    key: "{card.scryfall_data.id}",
                    card,
                    open: printing_open,
                    mode: PrintingsMode::Pick,
                    on_save: move |picked: Card| driver.dispatch(Action::SwapPrinting(Box::new(picked))),
                }
            }
        }
        if !deck_column {
            DeckDrawerSheet { open: deck_open, drawer: deck_drawer, on_retry: deck_retry }
        }
        // The panel follows a source switch itself, keeping an edited draft over the new filter.
        CardFilterPanel {
            open: filter_open,
            filter,
            config: panel_config,
            on_apply: apply_filter,
        }
        AddCardsHintDialog {
            open: hint_open,
            source: at,
            deck: deck_button,
            synergy: synergy_button,
        }
    }
}
