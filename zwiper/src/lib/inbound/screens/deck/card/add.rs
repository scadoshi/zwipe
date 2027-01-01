//! Add deck cards: swipe through search results or the maybeboard to build a deck.
//!
//! What the screen knows and does is `zwipe_ui::screens::add_cards`; this
//! file draws its state, performs its effects and keeps the gestures, the
//! card's entrance, image easing and the sheets.

use std::collections::HashMap;
use std::future::Future;

use components::hint::{ContentHintDialog, guide_for_one_time};
use components::icons::{self, BoltIcon, EyeIcon};
use components::swipe_stack::{SwipeDock, use_swipe_control};
use components::{
    ADD_LABELS, DeckDrawerSheet, DeckOpener, DockAction, DockButtonGhost, DockFilter, FromRow,
    Mounted, RootModel, ScreenLoadFailed, TOAST_NORMAL, ToastOptions, Toasts, use_back_online,
    use_mounted, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::domain::deck::Board;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::card::UniversesBeyond;
use zwipe_ui::filter::draft::{self, ResetRule, SheetConfig};
use zwipe_ui::generation::Ticket;
use zwipe_ui::hint::one_time::{self, DeckLayout};
use zwipe_ui::screens::add_cards::{
    self, Action, Destination, Effect, Pile, Reversal, Source, State, UndoClaim,
};
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::stack;
use zwipe_ui::stores::{parked, undo};
use zwipe_ui::timing::PILE_REVEAL_FALLBACK;
use zwipe_ui::write_repeat::{self, WriteKey, Written};

use super::components::card_info::{CardDetailsSheet, CardSkeleton};
use super::components::printing_sheet::PrintingSheet;
use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::auth::ensure_session::EnsureFresh;
use crate::inbound::components::card_filter::CardFilterPanel;
use crate::inbound::components::interactions::swipe::SwipeStack;
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::on_bump::use_on_bump;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::swipe_confirm::{self, Said};
use crate::inbound::components::swipe_screen::SwipeScreenBody;
use crate::inbound::components::telemetry::flush_loop;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen, component, screen};
use crate::inbound::components::{hint_dialog, ui_toast};
use crate::inbound::router::Router;
use crate::inbound::screens::deck::card::components::action_history::AddAction;
use crate::inbound::screens::deck::card::components::add_stack_cache::{
    AddStackCache, ParkedStack,
};
use crate::inbound::screens::deck::card::components::filter_store::{FilterScope, FilterStore};
use crate::inbound::screens::deck::card::components::flippable_card_image;
use crate::inbound::screens::deck::card::components::undo_log::{UndoAction, UndoStore};
use crate::inbound::screens::deck::missing_deck;
use crate::outbound::timer;

/// Pixels a downward pull on the end card travels to undo the last swipe.
const BACK_PULL_PX: f64 = 60.0;

/// The screen's model with the handles that perform its effects. Copy, so
/// every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    /// The model and its writes out, in the root, so a write that answers after the screen goes
    /// still lands; Back shares it while one is out.
    root: RootModel<State>,
    /// Parked stacks, which an answer after the screen goes brings up to date.
    stack_cache: AddStackCache,
    /// Whether this screen is still up, for a write's answer that lands after it goes.
    mounted: Mounted,
    deck_id: Uuid,
    navigator: Navigator,
    toast: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    usage_buffer: Signal<UsageBuffer>,
    undo_store: UndoStore,
    filter_store: FilterStore,
    /// The filter the sheet edits; the model reads it on every rerun.
    filter_builder: Signal<CardQueryBuilder>,
    /// Bumped to rerun the filter; the filter sheet's sections reset on it.
    filter_reset_counter: Signal<u32>,
    /// The side the Search card on top enters from after an undo; the swipe
    /// stack clears it when the entrance ends.
    search_entering: Signal<Option<Direction>>,
    /// The same for the maybeboard pile.
    maybeboard_entering: Signal<Option<Direction>>,
    hint_open: Signal<bool>,
    /// The swipe confirmation chip's words.
    said: Said,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.root.model;
        let effects = model.write().update(action);
        for effect in effects {
            if self.mounted.get() || effect.outlives_screen() {
                self.perform(effect);
            }
        }
        if self.root.is_left()
            && let Some(parked) = model.peek().parked()
        {
            let mut stacks = self.stack_cache;
            stacks.repark(self.deck_id, from_shared(parked));
        }
    }

    /// Runs `write` and hands its answer to the model, even once the screen has gone; keyed by
    /// deck and card, so a card's writes reach the server in order and the deck's reads wait.
    fn write(self, key: (Uuid, Uuid), write: impl Future<Output = Action> + 'static) {
        self.root
            .write(Some(key), async move { self.dispatch(write.await) });
    }

    /// What a failed write toasts: `named` once the screen has gone, since no card is there to
    /// show it, else `here`.
    fn failure(self, named: Option<String>, here: impl FnOnce() -> String) -> String {
        named.filter(|_| !self.mounted.get()).unwrap_or_else(here)
    }

    /// `say` of the name of the card the write holding `ticket` changes.
    fn name_out(self, ticket: Ticket, say: impl FnOnce(&str) -> String) -> Option<String> {
        let model = self.root.model.peek();
        model
            .card_out(ticket)
            .map(|card| say(&card.scryfall_data.name))
    }

    /// Takes back the swipe an undo just reversed on `pile`, which left by `from`, while its
    /// counts still wait to flush; only Search swipes made a signal.
    fn take_back(self, pile: Source, from: stack::Direction) {
        let usage = self.usage_buffer.peek();
        usage.take_back_swipe(from);
        if pile == Source::Search {
            let card = self
                .root
                .model
                .peek()
                .current()
                .and_then(|c| c.scryfall_data.oracle_id);
            usage.take_back_signal(self.deck_id, card, from);
        }
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    #[expect(
        clippy::too_many_lines,
        reason = "a flat dispatch with one short arm per effect; the work lives in the methods it calls"
    )]
    fn perform(self, effect: Effect) {
        let Self {
            deck_id,
            navigator,
            toast,
            session,
            client,
            usage_buffer,
            mut undo_store,
            mut filter_store,
            mut filter_builder,
            mut filter_reset_counter,
            hint_open,
            ..
        } = self;
        match effect {
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(hint.key(), session, client, hint_open);
            }
            Effect::FetchDeck { ticket, deck_id } => self.fetch_deck(ticket, deck_id),
            Effect::RefreshMaybeboard { ticket, deck_id } => {
                self.refresh_maybeboard(ticket, deck_id);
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
                ..
            } => self.skip_card(ticket, deck_id, oracle_id),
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
                let taken = undo_store.take_newest(deck_id, |a| claims(claim, a));
                self.dispatch(Action::Taken { ticket, taken });
            }
            Effect::UndoAdd {
                ticket,
                deck_id,
                card_id,
                board,
            } => self.undo_add(ticket, deck_id, card_id, board),
            Effect::UndoPromote {
                ticket,
                deck_id,
                card_id,
            } => self.undo_promote(ticket, deck_id, card_id),
            Effect::RecordUndo { deck_id, action } => {
                undo_store.record(deck_id, action);
            }
            Effect::Enter { pile, from } => {
                self.take_back(pile, from);
                self.entering(pile).set(Some(direction(from)));
            }
            Effect::StopEnter(pile) => self.entering(pile).set(None),
            Effect::SetFilter(filter) => filter_builder.set(filter),
            Effect::Rerun => {
                let current = *filter_reset_counter.peek();
                filter_reset_counter.set(current.wrapping_add(1));
            }
            Effect::ParkFilter { source, filter } => {
                filter_store.park(scope(source), deck_id, filter);
            }
            Effect::EaseImages => flippable_card_image::reset_image_ease(),
            Effect::PileEnd {
                deck_id,
                kind,
                synergy,
            } => usage_buffer.peek().record_pile_end(deck_id, kind, synergy),
            Effect::Navigate(Destination::Previous) | Effect::Replace(Destination::Previous) => {
                navigator.go_back();
            }
            Effect::Navigate(Destination::DeckList) | Effect::Replace(Destination::DeckList) => {
                navigator.replace(Router::DeckList {});
            }
            Effect::Toast(raised) => ui_toast::raise(toast, raised),
            Effect::Confirm(said) | Effect::Quiet(said) => swipe_confirm::confirm(self.said, &said),
        }
    }

    /// Fetches the deck quietly.
    fn fetch_deck(self, ticket: Ticket, deck_id: Uuid) {
        let Self { authed, toast, .. } = self;
        spawn(async move {
            // This deck's writes out land first, so the reply holds them, unless one stalls.
            ::components::writes_settled(deck_id, timer::sleep(::components::SETTLE_WAIT)).await;
            // Quiet: the screen works without deck context; telemetry
            // still records the failure. A missing deck is the exception.
            let deck = authed
                .try_run_quiet("load_deck_context", |c, s| async move {
                    c.fetch_deck(deck_id, &s).await
                })
                .await;
            self.dispatch(missing_deck::settle_quiet(
                toast,
                deck,
                |deck| Action::DeckLoaded {
                    ticket,
                    deck: Box::new(deck),
                },
                Action::Gone { ticket },
                Action::Failed { ticket },
            ));
        });
    }

    /// Fetches the deck again for its maybeboard.
    fn refresh_maybeboard(self, ticket: Ticket, deck_id: Uuid) {
        let Self { authed, .. } = self;
        // With no deck in yet, the pile already says it couldn't load.
        let said = if self.root.model.peek().is_deck_loaded() {
            |_: &ClientError| false
        } else {
            |_: &ClientError| true
        };
        spawn(async move {
            // This deck's writes out land first, so the reply holds them, unless one stalls.
            ::components::writes_settled(deck_id, timer::sleep(::components::SETTLE_WAIT)).await;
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
                Err(_) => Action::Failed { ticket },
            });
        });
    }

    /// Searches from the top, flushing buffered usage first. The pile says a failure in place of
    /// its cards.
    fn search(self, ticket: Ticket, deck_id: Uuid, query: CardQuery) {
        let Self {
            authed,
            session,
            client,
            usage_buffer,
            ..
        } = self;
        spawn(async move {
            // Buffered usage feeds synergy ordering, so it goes out
            // before the search.
            flush_loop::flush_once(&usage_buffer(), &client, &session).await;
            let reply = authed
                .try_run_on_page(
                    "search_cards",
                    |_| true,
                    |c, s| async move {
                        c.search_deck_cards(deck_id, &query, UniversesBeyond::FollowSetting, &s)
                            .await
                    },
                )
                .await;
            self.dispatch(match reply {
                Ok(page) => Action::Searched { ticket, page },
                Err(_) => Action::Failed { ticket },
            });
        });
    }

    /// Fetches the next page.
    fn load_more(self, ticket: Ticket, deck_id: Uuid, query: CardQuery) {
        let Self { authed, .. } = self;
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

    /// Posts a skip quietly.
    fn skip_card(self, ticket: Ticket, deck_id: Uuid, oracle_id: Uuid) {
        let Self { authed, toast, .. } = self;
        let failed = self.name_out(ticket, add_cards::skip_failed);
        self.write((deck_id, oracle_id), async move {
            // Quiet: fires on every left swipe; a per-swipe toast on a
            // bad connection would bury the screen. A refused skip puts
            // the card back with a Not skipped chip.
            let skipped = authed
                .run_quiet("skip_card", |c, s| async move {
                    c.skip_deck_card(deck_id, oracle_id, &s).await
                })
                .await;
            if skipped.is_some() {
                return Action::Landed { ticket };
            }
            // With the screen gone there's no chip to say it.
            if let Some(failed) = failed.filter(|_| !self.mounted.get()) {
                toast.error(
                    components::carry_title(&failed),
                    ToastOptions::default().duration(TOAST_NORMAL),
                );
            }
            Action::Failed { ticket }
        });
    }

    /// Deletes a skip.
    fn unskip_card(self, deck_id: Uuid, oracle_id: Uuid) {
        let Self { authed, root, .. } = self;
        // The undo has put the skipped card back on top.
        let failed = root
            .model
            .peek()
            .current()
            .map(|card| add_cards::undo_failed(&card.scryfall_data.name));
        root.write(Some((deck_id, oracle_id)), async move {
            let sent = authed
                .try_run_saying(
                    "undo_skip",
                    |e| self.failure(failed, || e.user_message_or(undo::UNDO_FAILED)),
                    |c, s| async move { c.unskip_deck_card(deck_id, oracle_id, &s).await },
                )
                .await;
            let reversal = Reversal::Skip(oracle_id);
            self.dispatch(match sent {
                Ok(()) => Action::Reversed(reversal),
                Err(_) => Action::ReversalRefused(reversal),
            });
        });
    }

    /// Deletes a card whose add was undone while it was in flight.
    fn delete_undone_add(self, deck_id: Uuid, card_id: Uuid) {
        let Self { authed, root, .. } = self;
        let failed = root
            .model
            .peek()
            .card_dealt(card_id)
            .map(|card| add_cards::undo_failed(&card.scryfall_data.name));
        root.write(Some((deck_id, card_id)), async move {
            let sent = authed
                .try_run_saying(
                    "undo_add",
                    |e| self.failure(failed, || e.user_message_or(undo::UNDO_FAILED)),
                    |c, s| async move { c.delete_undone_deck_card(deck_id, card_id, &s).await },
                )
                .await;
            let reversal = Reversal::Add(card_id);
            self.dispatch(match sent {
                Ok(()) => Action::Reversed(reversal),
                Err(_) => Action::ReversalRefused(reversal),
            });
        });
    }

    /// Creates one copy of `card` on `board`.
    fn add_card(self, ticket: Ticket, deck_id: Uuid, card: &Card, board: Board) {
        let Self { authed, .. } = self;
        let request = add_cards::add_request(card, board);
        let operation = if board.is_maybeboard() {
            "add_maybeboard"
        } else {
            "add_card"
        };
        let card_id = card.scryfall_data.id;
        let key = WriteKey::add(deck_id, card_id);
        let sent = request.clone();
        let failed = Some(add_cards::add_failed(&card.scryfall_data.name, board));
        self.write((deck_id, card_id), async move {
            let say = |e: &ClientError| self.failure(failed, || e.to_user_message());
            let added = authed
                .run_add(operation, key, deck_id, &sent, say, |c, s| async move {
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
        let Self { authed, .. } = self;
        let request = add_cards::board_request(Board::Deck);
        let failed = self.name_out(ticket, |name| add_cards::add_failed(name, Board::Deck));
        self.write((deck_id, card_id), async move {
            let moved = authed
                .try_run_saying(
                    "promote_maybeboard",
                    |e| self.failure(failed, || e.to_user_message()),
                    |c, s| async move { c.update_deck_card(deck_id, card_id, &request, &s).await },
                )
                .await;
            match moved {
                Ok(_) => Action::Landed { ticket },
                Err(_) => Action::Failed { ticket },
            }
        });
    }

    /// The entrance signal for `pile`.
    fn entering(self, pile: Source) -> Signal<Option<Direction>> {
        match pile {
            Source::Search => self.search_entering,
            Source::Maybeboard => self.maybeboard_entering,
        }
    }

    /// Undoes an add to `board`: deletes the card.
    fn undo_add(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid, board: Board) {
        let operation = if board.is_maybeboard() {
            "undo_maybe"
        } else {
            "undo_add"
        };
        self.undo_write(
            ticket,
            (deck_id, card_id),
            operation,
            async move |client: ZwipeClient, session: Session| {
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
            "undo_maybeboard",
            async move |client: ZwipeClient, session: Session| {
                let back = add_cards::board_request(Board::Maybeboard);
                client
                    .update_deck_card(deck_id, card_id, &back, &session)
                    .await
                    .map(|_| ())
            },
        );
    }

    /// An undo's call: refreshes the session, then runs `call`. A refresh that fails answers
    /// [`Action::NotSent`], which takes the undo back; a call that fails puts the swipe back.
    /// Either toasts.
    fn undo_write<Fut>(
        self,
        ticket: Ticket,
        key: (Uuid, Uuid),
        operation: &'static str,
        call: impl FnOnce(ZwipeClient, Session) -> Fut + 'static,
    ) where
        Fut: Future<Output = Result<(), ClientError>>,
    {
        let Self {
            toast,
            session,
            client,
            usage_buffer,
            ..
        } = self;
        let failed = self.name_out(ticket, add_cards::undo_failed);
        self.write(key, async move {
            let fresh = match session.ensure_fresh(client).await {
                Ok(fresh) => fresh,
                Err(e) => {
                    usage_buffer.peek().report_error(
                        screen::DECK_CARD_ADD,
                        component::NONE,
                        operation,
                        &e,
                    );
                    let said = self.failure(failed, || e.to_user_message());
                    toast.error(components::carry_title(&said), ToastOptions::default());
                    return Action::NotSent { ticket };
                }
            };
            let http = client.peek().clone();
            match call(http, fresh).await {
                Ok(()) => Action::Landed { ticket },
                Err(e) => {
                    tracing::warn!("{operation} failed: {e}");
                    let said = self.failure(failed, || undo::UNDO_FAILED.to_owned());
                    toast.error(components::carry_title(&said), ToastOptions::default());
                    Action::Failed { ticket }
                }
            }
        });
    }
}

/// The filter store's scope for a source.
fn scope(source: Source) -> FilterScope {
    match source {
        Source::Search => FilterScope::AddSearch,
        Source::Maybeboard => FilterScope::AddMaybeboard,
    }
}

/// The app's swipe direction for a side the model names.
pub(super) fn direction(side: stack::Direction) -> Direction {
    match side {
        stack::Direction::Left => Direction::Left,
        stack::Direction::Right => Direction::Right,
        stack::Direction::Up => Direction::Up,
    }
}

/// The model's side for a swipe that commits a card.
fn side(direction: Direction) -> Option<stack::Direction> {
    match direction {
        Direction::Left => Some(stack::Direction::Left),
        Direction::Right => Some(stack::Direction::Right),
        Direction::Up => Some(stack::Direction::Up),
        Direction::Down => None,
    }
}

/// Whether `action` is the undo log entry `claim` takes back.
pub(super) fn claims(claim: UndoClaim, action: &UndoAction) -> bool {
    match (claim, action) {
        (UndoClaim::Added { card_id }, UndoAction::Added { card_id: added, .. }) => {
            *added == card_id
        }
        (
            UndoClaim::MovedBoard { card_id, from },
            UndoAction::MovedBoard {
                card_id: moved,
                from: left,
                ..
            },
        ) => *moved == card_id && *left == from,
        _ => false,
    }
}

/// The app's parked stack as zwipe-ui's.
fn into_shared(parked: ParkedStack) -> parked::ParkedStack {
    parked::ParkedStack {
        cards: parked.cards,
        index: parked.index,
        history: parked.history.into_iter().map(shared_action).collect(),
        filter: parked.filter,
        exhausted: parked.exhausted,
    }
}

/// zwipe-ui's parked stack as the app's.
fn from_shared(parked: parked::ParkedStack) -> ParkedStack {
    ParkedStack {
        cards: parked.cards,
        index: parked.index,
        history: parked.history.into_iter().map(app_action).collect(),
        filter: parked.filter,
        exhausted: parked.exhausted,
    }
}

/// The app's search swipe as zwipe-ui's.
fn shared_action(action: AddAction) -> stack::AddAction {
    match action {
        AddAction::Skip => stack::AddAction::Skip,
        AddAction::Add => stack::AddAction::Add,
        AddAction::Maybe => stack::AddAction::Maybe,
    }
}

/// zwipe-ui's search swipe as the app's.
fn app_action(action: stack::AddAction) -> AddAction {
    match action {
        stack::AddAction::Skip => AddAction::Skip,
        stack::AddAction::Add => AddAction::Add,
        stack::AddAction::Maybe => AddAction::Maybe,
    }
}

/// The Add cards screen for `deck_id`, mounted afresh for each deck.
///
/// Back between two decks' Add keeps the route and changes only `deck_id`. Keyed on the deck,
/// the second deck gets a screen of its own, never the first deck's stack.
#[component]
pub fn Add(deck_id: Uuid) -> Element {
    rsx! {
        components::Remount { id: "{deck_id}", AddFor { deck_id } }
    }
}

/// [`Add`] for one deck: every hook in it belongs to `deck_id`.
#[component]
fn AddFor(deck_id: Uuid) -> Element {
    // This screen's own filter: seeded from the per-(screen, deck) store and
    // provided as context so the filter modules bind to it. Mount always
    // starts on the Search source, so the seed is the AddSearch scope.
    let mut filter_store: FilterStore = use_context();
    let restored_filter = filter_store.restore(FilterScope::AddSearch, deck_id);
    let filter_builder: Signal<CardQueryBuilder> = {
        let restored = restored_filter.clone();
        use_signal(move || restored.unwrap_or_default())
    };
    use_context_provider(|| filter_builder);
    // Bumped to rerun the filter; the filter sheet's sections reset on it.
    let filter_reset_counter: Signal<u32> = use_signal(|| 0);
    use_context_provider(|| filter_reset_counter);
    // Parked stacks per deck, so returning resumes mid-stack.
    let mut stack_cache: AddStackCache = use_context();

    let show_details = use_signal(|| false);
    // The dock's Image button asks the stack to lift its top card.
    let lift_top = use_signal(|| false);
    // The face each card shows, the front where it has none: its stack image and its details
    // drawer show it, and either's flip turns it, so the image and the details turn together.
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let mut printing_open = use_signal(|| false);
    let deck_open = use_signal(|| false);
    let mut filters_overlay_open = use_signal(|| false);
    // Gesture start point for the end-of-stack skeleton, which accepts a
    // down-swipe to undo back into the pile (no card, so no SwipeStack).
    let mut end_swipe_start: Signal<Option<(f64, f64)>> = use_signal(|| None);

    let usage_buffer: Signal<UsageBuffer> = use_context();
    let mut driver = Driver {
        mounted: use_mounted(),
        root: RootModel::use_rejoined(
            || stack_cache.left(deck_id),
            || State::remembering(filter_store.restore_seeded(deck_id)),
        ),
        stack_cache,
        deck_id,
        navigator: use_navigator(),
        toast: use_toast(),
        authed: use_authed(Screen::Deck(DeckScreen::CardAdd)),
        session: use_context(),
        client: use_context(),
        usage_buffer,
        undo_store: use_context(),
        filter_store,
        filter_builder,
        filter_reset_counter,
        search_entering: use_signal(|| None),
        maybeboard_entering: use_signal(|| None),
        hint_open: use_signal(|| false),
        said: components::use_kept("add said", || None),
    };

    // Load runs in the first render so the hint opens with the screen.
    use_hook(move || {
        let mut model = driver.root.model;
        model.write().come_back();
        let parked = stack_cache.take(deck_id).map(into_shared).map(Box::new);
        driver.dispatch(Action::Load {
            deck_id,
            filter: restored_filter,
            parked,
        });
    });
    // A load that failed offline goes again once the connection is back.
    use_back_online(Callback::new(move |()| driver.dispatch(Action::Retry)));
    // Each deck card's image shines as its copy is.
    components::use_pile_finishes(move || {
        components::copy_finishes(driver.root.model.read().entries())
    });

    // Every bump after the first render is an applied filter or a rerun the
    // model asked for: hand the filter to the model. Until it has, the screen
    // draws the ghost, so the frame after Apply never shows the old top card.
    let mut handled_bump = use_signal(|| *filter_reset_counter.peek());
    use_on_bump(filter_reset_counter, move || {
        handled_bump.set(*filter_reset_counter.peek());
        let filter = filter_builder.peek().clone();
        driver.dispatch(Action::Filter(filter));
    });
    let filter_pending = filter_reset_counter() != handled_bump();

    // A new pile stays behind the ghost until its top card's image shows, or
    // until the fallback, so a stalled image never hides the pile.
    let revealing = driver.root.model.read().revealing();
    use_effect(use_reactive!(|revealing| {
        if let Some(ticket) = revealing {
            spawn(async move {
                timer::sleep(PILE_REVEAL_FALLBACK).await;
                driver.dispatch(Action::TopShown { ticket });
            });
        }
    }));

    // Park this screen's filter under the live source, and the search stack
    // so returning resumes mid-stack, on leave.
    use_drop(move || {
        let model = driver.root.model.peek();
        filter_store.park(
            scope(model.source()),
            deck_id,
            filter_builder.peek().clone(),
        );
        if let Some(seeded) = model.seeded() {
            filter_store.park_seeded(deck_id, seeded.clone());
        }
        if let Some(parked) = model.parked() {
            stack_cache.park(deck_id, from_shared(parked));
        }
        drop(model);
        stack_cache.leave(deck_id, driver.root);
        driver.root.leave();
    });

    // The maybeboard pile takes no up swipe: its cards are on the maybeboard already.
    let allowed = if driver.root.model.read().takes_up() {
        vec![
            Direction::Left,
            Direction::Right,
            Direction::Up,
            Direction::Down,
        ]
    } else {
        vec![Direction::Left, Direction::Right, Direction::Down]
    };

    // A committed swipe: telemetry first, then the model.
    let on_swipe = move |direction: Direction, card: &Card| {
        usage_buffer.peek().record_swipe(direction);
        let committed = side(direction);
        if committed.is_some() && driver.root.model.peek().source() == Source::Search {
            usage_buffer
                .peek()
                .record_signal(deck_id, card.scryfall_data.oracle_id, direction);
        }
        driver.dispatch(committed.map_or(Action::Undo, Action::Swipe));
    };

    let deck_drawer = use_memo(move || driver.root.model.read().drawer());
    let (
        source,
        pile,
        ghost_note,
        ghost_detail,
        end_spans,
        load_failure,
        window,
        current,
        printing_card,
        shows_synergy,
        context,
        shows_dot,
        filter_on,
        deck_loading,
        deck_failed,
        deck_button,
        synergy_button,
    ) = {
        let model = driver.root.model.read();
        (
            model.source(),
            model.pile(),
            model.ghost_note(),
            model.ghost_synergy_note(),
            model.end_spans(),
            model.load_failure(),
            model.window().to_vec(),
            model.current().cloned(),
            model.printing_card().cloned(),
            model.shows_synergy(),
            model.filter_context(&filter_builder.read()),
            model.shows_dot(&filter_builder.read()),
            model.filter_on(&filter_builder.read()),
            model.deck_loading(),
            model.deck_failed(),
            model.deck_button(),
            model.synergy_button(),
        )
    };
    let load_failed = load_failure.is_some();
    let deck_retry =
        deck_failed.then(|| EventHandler::new(move |()| driver.dispatch(Action::Retry)));
    // Only the server search needs intent: Maybeboard filters client-side
    // and its default is a blank filter, so an empty Apply there (e.g. right
    // after Reset) must commit, not warn.
    let panel_config = SheetConfig {
        show_format: true,
        validate: source == Source::Search,
        deck_format: match source {
            Source::Search => context.format,
            Source::Maybeboard => None,
        },
        reset: match source {
            Source::Search => ResetRule::AddSearch(context),
            Source::Maybeboard => ResetRule::AddMaybeboard,
        },
        ..SheetConfig::default()
    };
    let apply_filter = move |applied: CardQueryBuilder| {
        let mut filter_builder = filter_builder;
        let mut filter_reset_counter = filter_reset_counter;
        filter_builder.set(applied);
        let next = filter_reset_counter.peek().wrapping_add(1);
        filter_reset_counter.set(next);
    };
    // The filter Reset would leave: what the dock's x applies, and the way back from a filter that
    // matched nothing.
    let cleared = draft::cleared(&panel_config.reset, &filter_builder.read());
    let on_clear = cleared
        .clone()
        .filter(|_| ghost_note == Some(stack::NO_CARDS_MATCH))
        .map(|reset| EventHandler::new(move |()| apply_filter(reset.clone())));
    let entering = driver.entering(source);
    let end_pull = move |end: (f64, f64), start: (f64, f64)| {
        let (dx, dy) = (end.0 - start.0, end.1 - start.1);
        if dy >= BACK_PULL_PX && dy.abs() > dx.abs() {
            driver.dispatch(Action::Undo);
        }
    };

    let no_card = current.is_none();
    let control = use_swipe_control();
    let (can_undo, takes_up) = {
        let model = driver.root.model.read();
        (model.can_undo(), model.takes_up())
    };
    // Until the deck and the first pile land, with no swipe yet to take back, the From row and
    // the docks are ghosts too.
    let ghost = !load_failed && !can_undo && (deck_loading || pile == Pile::Loading);
    let labels = if takes_up {
        ADD_LABELS
    } else {
        ADD_LABELS.without_up()
    };
    rsx! {
            div { class: "screen",
                ScreenHeader {
                    back: move |()| driver.dispatch(Action::Back),
                    title: add_cards::TITLE,
                    on_hint: move |()| driver.hint_open.set(true),
                }

                SwipeScreenBody {
                // From and a chip per source on their own line above the card,
                // the current one picked. The last swipe's chips take the
                // line's right end.
                top: rsx! {
                FromRow {
                    picked: source,
                    on_pick: move |next: Source| {
                        let remembered = filter_store.restore(scope(next), deck_id);
                        driver.dispatch(Action::PickSource { source: next, remembered });
                    },
                    said: (driver.said)(),
                    at_end: false,
                    loading: ghost,
                }
                },

                card: rsx! {
                    if source == Source::Search {
                        if filter_pending {
                            CardSkeleton {}
                        } else if pile == Pile::Cards || revealing.is_some() {
                            // While the pile reveals, the stack holds its own
                            // ghost, in the top card's box, and loads its
                            // images hidden; after, it holds the ghost until
                            // the top card's image is in and painted.
                            div { class: if revealing.is_some() { "swipe-reveal revealing" } else { "swipe-reveal" },
                                SwipeStack {
                                    control: Some(control),
                                    lift: Some(lift_top),
                                    faces: Some(faces),
                                    cards: window,
                                    allowed,
                                    entering,
                                    on_swipe_left: move |card: Card| on_swipe(Direction::Left, &card),
                                    on_swipe_right: move |card: Card| on_swipe(Direction::Right, &card),
                                    on_swipe_up: move |card: Card| on_swipe(Direction::Up, &card),
                                    on_swipe_down: move |card: Card| on_swipe(Direction::Down, &card),
                                    on_top_shown: move |()| {
                                        if let Some(ticket) = revealing {
                                            driver.dispatch(Action::TopShown { ticket });
                                        }
                                    },
                                    ghost: true,
                                    hold: revealing.is_some(),
                                }
                            }
                        } else if pile == Pile::End {
                            // Cursor sits one past the last card with nothing
                            // more coming: the skeleton stays down-swipeable so
                            // undo leads back into the pile.
                            div {
                                style: "display: flex; flex-direction: column; flex: 1; min-height: 0; width: 100%;",
                                ontouchstart: move |e: Event<TouchData>| {
                                    if let Some(t) = e.touches().into_iter().next() {
                                        let p = t.client_coordinates();
                                        end_swipe_start.set(Some((p.x, p.y)));
                                    }
                                },
                                ontouchend: move |e: Event<TouchData>| {
                                    let Some(start) = end_swipe_start() else {
                                        return;
                                    };
                                    end_swipe_start.set(None);
                                    if let Some(t) = e.touches_changed().into_iter().next() {
                                        let p = t.client_coordinates();
                                        end_pull((p.x, p.y), start);
                                    }
                                },
                                onmousedown: move |e: Event<MouseData>| {
                                    let p = e.client_coordinates();
                                    end_swipe_start.set(Some((p.x, p.y)));
                                },
                                onmouseup: move |e: Event<MouseData>| {
                                    let Some(start) = end_swipe_start() else {
                                        return;
                                    };
                                    end_swipe_start.set(None);
                                    let p = e.client_coordinates();
                                    end_pull((p.x, p.y), start);
                                },
                                CardSkeleton { spans: end_spans }
                            }
                        } else if let Some(message) = load_failure {
                            ScreenLoadFailed { message, on_retry: move |()| driver.dispatch(Action::Retry) }
                        } else {
                            CardSkeleton { note: ghost_note.map(str::to_owned), detail: ghost_detail.map(str::to_owned), on_clear }
                        }
                    } else {
                        // Maybeboard mode
                        if pile == Pile::Cards {
                            SwipeStack {
                                control: Some(control),
                                lift: Some(lift_top),
                                faces: Some(faces),
                                cards: window,
                                allowed,
                                entering,
                                on_swipe_left: move |card: Card| on_swipe(Direction::Left, &card),
                                on_swipe_right: move |card: Card| on_swipe(Direction::Right, &card),
                                on_swipe_up: move |card: Card| on_swipe(Direction::Up, &card),
                                on_swipe_down: move |card: Card| on_swipe(Direction::Down, &card),
                            }

                        } else if let Some(message) = load_failure {
                            ScreenLoadFailed { message, on_retry: move |()| driver.dispatch(Action::Retry) }
                        } else {
                            CardSkeleton { note: ghost_note.map(str::to_owned), detail: ghost_detail.map(str::to_owned), spans: end_spans, on_clear }
                        }
                    }
                },
                }

            // The bottom row: the swipes' arrows over the action dock (synergy, filter, refresh,
            // card details, the deck's count), at the right.
            div { class: "swipe-bottom-row",
                SwipeDock {
                    control,
                    buttons: labels.buttons(),
                    // Off while the pile is loading or revealing, when no card shows to take it.
                    card_on_top: !no_card && !filter_pending && revealing.is_none(),
                    can_undo,
                    ghost,
                    labeled: false,
                    on_undo: move |()| driver.dispatch(Action::Undo),
                div { class: "action-dock",
                    if shows_synergy {
                        if ghost {
                            DockButtonGhost {}
                        } else {
                            // Synergy on or off: constrains the stack to the commander's
                            // synergy pool, then sorts within it. Lit while on.
                            button {
                                class: if filter_builder.read().synergy() { "action-dock-btn action-dock-on" } else { "action-dock-btn" },
                                "aria-label": add_cards::SYNERGY,
                                "aria-pressed": "{filter_builder.read().synergy()}",
                                onclick: move |_| driver.dispatch(Action::ToggleSynergy),
                                BoltIcon {}
                            }
                        }
                    }
                    DockFilter {
                        label: add_cards::FILTER,
                        dot: shows_dot,
                        active: filter_on,
                        ghost,
                        onclick: move |()| filters_overlay_open.set(true),
                        on_reset: move |()| {
                            if let Some(reset) = cleared.clone() {
                                apply_filter(reset);
                            }
                        },
                    }
                    if ghost {
                        DockButtonGhost {}
                        DockButtonGhost {}
                    } else {
                        DockAction {
                            label: add_cards::REFRESH,
                            icon: icons::REFRESH,
                            onclick: move |()| driver.dispatch(Action::Refresh),
                        }
                        button {
                            class: "action-dock-btn",
                            "aria-label": "Card details",
                            disabled: no_card,
                            onclick: move |_| {
                                let mut open = show_details;
                                open.toggle();
                            },
                            EyeIcon {}
                        }
                    }
                    DeckOpener {
                        fill: deck_drawer.read().as_ref().and_then(|d| d.fill),
                        loading: deck_loading || ghost,
                        open: deck_open,
                    }
                }
                }
            }

            // Root-mounted (siblings of the ActionBar), so the bottom sheets'
            // z-index covers the footer instead of stacking under it. The
            // maybeboard pile shows details without Printings.
            if source == Source::Maybeboard {
                if let Some(card) = current {
                    CardDetailsSheet {
                        on_image: move |()| {
                            let mut lift = lift_top;
                            lift.set(true);
                        },
                        open: show_details,
                        card,
                        faces: Some(faces),
                    }
                }
            } else if let Some(card) = current {
                CardDetailsSheet {
                    on_image: move |()| {
                        let mut lift = lift_top;
                        lift.set(true);
                    },
                    faces: Some(faces),
                    open: show_details,
                    card,
                    on_printings: move |()| printing_open.set(true),
                }
            }

            // After the details sheet so it draws over it. Pick a printing →
            // re-skin the focused card and close only Printings; swipe-right adds
            // that printing.
            if let Some(card) = printing_card {
                PrintingSheet {
                    host_screen: screen::DECK_CARD_ADD,
                    card,
                    open: printing_open,
                    on_save: move |new_card: Card| driver.dispatch(Action::SwapPrinting(Box::new(new_card))),
                    mode: PrintingsMode::Pick,
                }
            }

            DeckDrawerSheet { open: deck_open, drawer: deck_drawer, on_retry: deck_retry }
            ContentHintDialog {
                open: driver.hint_open,
                content: one_time::add_for_dock(source, DeckLayout::Narrow, deck_button, synergy_button),
                actions: guide_for_one_time(OneTimeHint::AddDeckCards),
            }

            CardFilterPanel {
                open: filters_overlay_open,
                filter: filter_builder,
                config: panel_config,
                on_apply: apply_filter,
            }
            }
    }
}
