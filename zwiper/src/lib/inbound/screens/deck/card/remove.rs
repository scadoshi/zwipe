//! Remove deck cards: swipe through a deck's cards to trim it.
//!
//! What the screen knows and does is `zwipe_ui::screens::remove_cards`; this
//! file draws its state, performs its effects and keeps the gestures, the
//! card's entrance and the sheets.

use std::collections::HashMap;
use std::future::Future;

use components::icons::{self, EyeIcon};
use components::swipe_stack::{SwipeDock, use_swipe_control};
use components::{
    DeckDrawerSheet, DeckOpener, DockAction, DockButtonGhost, DockFilter, FromRow, Mounted,
    REMOVE_LABELS, RootModel, ScreenLoadFailed, ToastOptions, Toasts, use_back_online, use_mounted,
    use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::card_sort_key::CardSortKey;
use zwipe_core::domain::deck::Board;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::deck_card::{HttpCreateDeckCard, HttpPatchDeckCard};
use zwipe_ui::filter::draft::{self, SheetConfig};
use zwipe_ui::filter::picker::Sources;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::deck_cards;
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::screens::remove_cards::parked::RemoveParking;
use zwipe_ui::screens::remove_cards::{
    self, Action, BoardFilter, Destination, Effect, State, Status, UndoClaim,
};
use zwipe_ui::stack;
use zwipe_ui::stores::undo as shared_undo;
use zwipe_ui::write_repeat::WriteKey;

use super::components::card_info::{CardDetailsSheet, CardSkeleton};
use super::components::filter_store::{FilterScope, FilterStore};
use super::components::printing_sheet::PrintingSheet;
use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::auth::ensure_session::EnsureFresh;
use crate::inbound::components::card_filter::CardFilterPanel;
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::interactions::swipe::config::SwipeConfig;
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::interactions::swipe::{SwipeDownArea, SwipeStack};
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::swipe_confirm::{self, Said};
use crate::inbound::components::swipe_screen::SwipeScreenBody;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen, component, screen};
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::inbound::screens::deck::card::components::undo_log::{UndoAction, UndoStore};
use crate::inbound::screens::deck::missing_deck;

/// Pixels a swipe travels to commit.
const SWIPE_DISTANCE_PX: f64 = 90.0;
/// Pixels per millisecond a flick needs to commit.
const SWIPE_SPEED_PX_PER_MS: f64 = 2.5;

/// The screen's model with the handles that perform its effects. Copy, so
/// every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    /// The model and its writes out, in the root, so a write that answers after the screen
    /// goes still lands.
    root: RootModel<State>,
    /// Whether the screen is still up; once it goes only the effects that settle a write run.
    mounted: Mounted,
    navigator: Navigator,
    toast: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    usage_buffer: Signal<UsageBuffer>,
    undo_store: UndoStore,
    /// The side the top card enters from after an undo; the swipe stack
    /// clears it when the entrance ends.
    entering: Signal<Option<Direction>>,
    hint_open: Signal<bool>,
    /// The deck's cards as loaded, for the filter sheet's pickers.
    deck_cards_for_filter: Signal<Vec<Card>>,
    /// Bumped to rerun the filter; the filter sheet's sections reset on it.
    filter_reset_counter: Signal<u32>,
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
    }

    /// Runs `write` and hands its answer to the model, even once the screen has gone; keyed by
    /// deck and card so a card's writes reach the server in order.
    fn write(self, deck_id: Uuid, card_id: Uuid, write: impl Future<Output = Action> + 'static) {
        self.root.write(Some((deck_id, card_id)), async move {
            self.dispatch(write.await);
        });
    }

    /// Reruns the filter, as the filter sheet does when it applies.
    fn bump_filter(self) {
        let mut counter = self.filter_reset_counter;
        let current = *counter.peek();
        counter.set(current.wrapping_add(1));
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        let Self {
            navigator,
            toast,
            authed,
            session,
            client,
            mut undo_store,
            mut entering,
            hint_open,
            ..
        } = self;
        match effect {
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(hint.key(), session, client, hint_open);
            }
            Effect::FetchDeck { ticket, deck_id } => self.fetch_deck(ticket, deck_id),
            Effect::DeleteDeckCard {
                ticket,
                deck_id,
                card_id,
            } => self.delete_card(ticket, deck_id, card_id),
            Effect::MoveDeckCard {
                ticket,
                deck_id,
                card_id,
                to,
            } => {
                let request = remove_cards::board_request(to);
                self.write(deck_id, card_id, async move {
                    let reply = authed
                        .run("move_card", |c, s| async move {
                            c.update_deck_card(deck_id, card_id, &request, &s).await
                        })
                        .await;
                    match reply {
                        Some(_) => Action::Landed { ticket },
                        None => Action::Failed { ticket },
                    }
                });
            }
            Effect::TakeUndo {
                ticket,
                deck_id,
                claim,
            } => {
                let taken = undo_store.take_newest(deck_id, |a| claims(claim, a));
                self.dispatch(Action::Taken { ticket, taken });
            }
            Effect::RestoreDeckCard {
                ticket,
                deck_id,
                card,
                board,
                quantity,
                mvp_at,
                finish,
            } => {
                let request = remove_cards::restore_request(&card, board, quantity, mvp_at, finish);
                self.restore_card(ticket, deck_id, card.scryfall_data.id, request);
            }
            Effect::RestoreBoard {
                ticket,
                deck_id,
                card_id,
                board,
            } => self.restore_board(ticket, deck_id, card_id, board),
            mark @ (Effect::RestoreStar { .. } | Effect::RestoreFlag { .. }) => {
                self.restore_mark(&mark);
            }
            Effect::RecordUndo { deck_id, action } => {
                undo_store.push(deck_id, action);
            }
            Effect::PruneUndo { deck_id, in_deck } => {
                undo_store.drop_removals_of(deck_id, &in_deck);
            }
            Effect::Enter(side) => {
                // An undo brought the card back: its swipe, and a remove's tally, leave the
                // counts they made, if they haven't flushed yet.
                self.usage_buffer.peek().take_back_swipe(side);
                if let Some((deck_id, oracle_id)) = self.root.model.peek().undone_removal(side) {
                    self.usage_buffer
                        .peek()
                        .take_back_removal(deck_id, oracle_id);
                }
                entering.set(Some(direction(side)));
            }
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

    /// Fetches the deck, handing its cards to the filter sheet before the model.
    fn fetch_deck(self, ticket: Ticket, deck_id: Uuid) {
        let Self {
            authed,
            mut deck_cards_for_filter,
            ..
        } = self;
        // The page says a load failed. A deck already on it stays there, so a refresh toasts, and
        // so does a gone deck, which leaves for the deck list.
        let said = if self.root.model.peek().status() == Status::Loading {
            |e: &ClientError| !e.is_deck_gone()
        } else {
            |_: &ClientError| false
        };
        spawn(async move {
            // This deck's writes out land first, so the deck read back holds them, unless one stalls.
            ::components::writes_settled(
                deck_id,
                crate::outbound::timer::sleep(::components::SETTLE_WAIT),
            )
            .await;
            let deck = authed
                .try_run_on_page("load_deck", said, |c, s| async move {
                    c.fetch_deck(deck_id, &s).await
                })
                .await;
            let action = missing_deck::settle(
                deck,
                |deck| {
                    deck_cards_for_filter
                        .set(deck.entries.iter().map(|e| e.card.clone()).collect());
                    Action::Loaded {
                        ticket,
                        deck: Box::new(deck),
                    }
                },
                Action::Gone { ticket },
                Action::Failed { ticket },
            );
            let loaded = matches!(action, Action::Loaded { .. });
            self.dispatch(action);
            if loaded {
                self.bump_filter();
            }
        });
    }

    /// Undoes a remove: creates the card again with its board, copies and star.
    fn restore_card(
        self,
        ticket: Ticket,
        deck_id: Uuid,
        card_id: Uuid,
        request: HttpCreateDeckCard,
    ) {
        let Self { toast, client, .. } = self;
        // Facade holdout: staged compensation (refresh failure cancels the
        // entrance; a failed call leaves the removal standing).
        self.write(deck_id, card_id, async move {
            let Some(session) = self.fresh_session().await else {
                return Action::Failed { ticket };
            };
            match client().create_deck_card(deck_id, &request, &session).await {
                Ok(deck_card) => Action::Restored {
                    ticket,
                    deck_card: Box::new(deck_card),
                },
                Err(e) => {
                    tracing::warn!("undo remove (create deck card) failed: {e}");
                    toast.error(
                        components::carry_title(shared_undo::UNDO_FAILED),
                        ToastOptions::default(),
                    );
                    Action::Failed { ticket }
                }
            }
        });
    }

    /// Deletes the card from the deck and answers with [`Action::Landed`] or [`Action::Failed`].
    fn delete_card(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        let authed = self.authed;
        self.write(deck_id, card_id, async move {
            // A lost earlier try that removed it reads as removed.
            let reply = authed
                .run_write(
                    "remove_card",
                    WriteKey::remove_card(deck_id, card_id),
                    |c, s| async move { c.delete_deck_card(deck_id, card_id, &s).await },
                )
                .await
                .or_landed(|| ());
            match reply {
                Some(()) => Action::Landed { ticket },
                None => Action::Failed { ticket },
            }
        });
    }

    /// Undoes a move: sends the card back to the board it left.
    fn restore_board(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid, board: Board) {
        let Self { toast, client, .. } = self;
        let request = remove_cards::board_request(board);
        // Facade holdout: staged compensation (refresh failure cancels the
        // entrance; a failed call leaves the move standing).
        self.write(deck_id, card_id, async move {
            let Some(session) = self.fresh_session().await else {
                return Action::Failed { ticket };
            };
            match client()
                .update_deck_card(deck_id, card_id, &request, &session)
                .await
            {
                Ok(_) => Action::Landed { ticket },
                Err(e) => {
                    tracing::warn!("undo board move (update deck card) failed: {e}");
                    toast.error(
                        components::carry_title(shared_undo::UNDO_FAILED),
                        ToastOptions::default(),
                    );
                    Action::Failed { ticket }
                }
            }
        });
    }

    /// Stars ([`Effect::RestoreStar`]) or flags ([`Effect::RestoreFlag`]) the card again once an
    /// undo has put it back; a refusal shows the server's word and the card stays back without the
    /// mark. Any other effect does nothing.
    fn restore_mark(self, effect: &Effect) {
        let (ticket, deck_id, card_id, request) = if let Effect::RestoreStar {
            ticket,
            deck_id,
            card_id,
        } = *effect
        {
            (ticket, deck_id, card_id, HttpPatchDeckCard::with_mvp(true))
        } else if let Effect::RestoreFlag {
            ticket,
            deck_id,
            card_id,
        } = *effect
        {
            (
                ticket,
                deck_id,
                card_id,
                HttpPatchDeckCard::with_flagged(true),
            )
        } else {
            return;
        };
        let Self { toast, client, .. } = self;
        self.write(deck_id, card_id, async move {
            let Some(session) = self.fresh_session().await else {
                return Action::Failed { ticket };
            };
            match client()
                .update_deck_card(deck_id, card_id, &request, &session)
                .await
            {
                Ok(_) => Action::Landed { ticket },
                Err(e) => {
                    tracing::warn!("undo mark (update deck card) failed: {e}");
                    toast.error(
                        components::carry_title(&e.to_user_message()),
                        ToastOptions::default(),
                    );
                    Action::Failed { ticket }
                }
            }
        });
    }

    /// A fresh session for an undo's call. On failure it reports the error,
    /// raises its toast and cancels the entrance.
    async fn fresh_session(self) -> Option<Session> {
        let Self {
            toast,
            session,
            client,
            usage_buffer,
            mut entering,
            ..
        } = self;
        match session.ensure_fresh(client).await {
            Ok(session) => Some(session),
            Err(e) => {
                usage_buffer.peek().report_error(
                    screen::DECK_CARD_REMOVE,
                    component::NONE,
                    "undo_remove",
                    &e,
                );
                toast.error(
                    components::carry_title(&e.to_user_message()),
                    ToastOptions::default(),
                );
                if self.mounted.get() {
                    entering.set(None);
                }
                None
            }
        }
    }
}

/// The app's swipe direction for a side the model names.
fn direction(side: stack::Direction) -> Direction {
    match side {
        stack::Direction::Left => Direction::Left,
        stack::Direction::Right => Direction::Right,
        stack::Direction::Up => Direction::Up,
    }
}

/// Whether `action` is the undo log entry `claim` takes back.
fn claims(claim: UndoClaim, action: &UndoAction) -> bool {
    match (claim, action) {
        (UndoClaim::Removed { card_id }, UndoAction::Removed { entry, .. }) => {
            entry.card.scryfall_data.id == card_id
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

/// The Remove cards screen for `deck_id`, mounted afresh for each deck.
///
/// Back between two decks' Remove keeps the route and changes only `deck_id`. Keyed on the
/// deck, the second deck gets a screen of its own, never the first deck's cards.
#[component]
pub fn Remove(deck_id: Uuid) -> Element {
    rsx! {
        components::Remount { id: "{deck_id}", RemoveFor { deck_id } }
    }
}

/// [`Remove`] for one deck: every hook in it belongs to `deck_id`.
#[component]
fn RemoveFor(deck_id: Uuid) -> Element {
    // This screen's own filter: seeded from the per-(screen, deck) store,
    // provided as context so the filter modules bind to it, parked on leave.
    let filter_store: FilterStore = use_context();
    let filter_builder: Signal<CardQueryBuilder> = use_signal(|| {
        filter_store
            .restore(FilterScope::Remove, deck_id)
            .unwrap_or_default()
    });
    use_context_provider(|| filter_builder);
    use_drop(move || {
        let mut store = filter_store;
        store.park(FilterScope::Remove, deck_id, filter_builder.peek().clone());
    });

    // Filter overlay state
    let mut filters_overlay_open = use_signal(|| false);

    let show_details = use_signal(|| false);
    // The dock's Image button asks the stack to lift its top card.
    let lift_top = use_signal(|| false);
    // The face each card shows, the front where it has none: its stack image and its details
    // drawer show it, and either's flip turns it, so the image and the details turn together.
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let mut printing_open = use_signal(|| false);
    let deck_open = use_signal(|| false);

    // Incrementing this re-runs the filter. Readers only see that it moved,
    // so bumps wrap.
    let filter_reset_counter: Signal<u32> = use_signal(|| 0);
    use_context_provider(|| filter_reset_counter);

    // The deck's cards, the filter's word pickers' lists.
    let deck_cards_for_filter: Signal<Vec<Card>> = use_signal(Vec::new);

    let root = RootModel::use_new(State::new);
    let driver = Driver {
        root,
        mounted: use_mounted(),
        navigator: use_navigator(),
        toast: use_toast(),
        authed: use_authed(Screen::Deck(DeckScreen::CardRemove)),
        session: use_context(),
        client: use_context(),
        usage_buffer: use_context(),
        // The global per-deck undo stack (walked by the deck cards screen's
        // Undo button). This screen records its deck mutations into the
        // parked stack and takes them back when its own gesture undo
        // reverses one.
        undo_store: use_context(),
        entering: use_signal(|| None),
        // Swipe vocabulary hint: auto-opens on this user's first visit, the
        // grayed "?" in the util bar reopens it on demand.
        hint_open: use_signal(|| false),
        deck_cards_for_filter,
        filter_reset_counter,
        said: components::use_kept("remove said", || None),
    };
    use_back_online(Callback::new(move |()| driver.dispatch(Action::Online)));
    let mut swipe_hint_open = driver.hint_open;
    let usage_buffer = driver.usage_buffer;
    let mut entering = driver.entering;

    // Offers the hint on the first render and loads the deck, once per mount, coming back to the
    // place this deck's Remove was left under the same filter, its last word in the chip; leaving
    // parks the place again.
    let mut remove_parking: Signal<RemoveParking> = use_context();
    let mut said = driver.said;
    use_hook(move || {
        let filter = filter_builder.peek().clone();
        let parked = remove_parking.write().take(deck_id, &filter);
        driver.dispatch(Action::Load { deck_id, filter });
        if let Some(parked) = parked {
            if let Some(word) = parked.last.clone()
                && said.peek().is_none()
            {
                said.set(Some((0, word)));
            }
            driver.dispatch(Action::Resume(Box::new(parked)));
        }
    });
    use_drop(move || {
        if let Ok(model) = driver.root.model.try_peek() {
            let mut place = model.parked();
            if let Some(place) = place.as_mut() {
                place.last = said
                    .try_peek()
                    .ok()
                    .and_then(|s| s.as_ref().map(|(_, word)| word.clone()));
            }
            remove_parking.write().park(deck_id, place);
        }
        driver.root.leave();
    });

    // Reruns the filter whenever the counter moves.
    use_effect(move || {
        let _ = filter_reset_counter();
        let filter = filter_builder.peek().clone();
        driver.dispatch(Action::Filter(filter));
    });

    // The empty end takes only the down swipe, which undoes.
    let down_config = SwipeConfig::new(
        vec![Direction::Down],
        SWIPE_DISTANCE_PX,
        SWIPE_SPEED_PX_PER_MS,
    );

    let deck_drawer = use_memo(move || driver.root.model.read().drawer());
    // Snapshot the model once per render.
    let state = driver.root.model.read();
    let stack_empty = state.is_empty();
    let can_undo = state.can_undo();
    let empty_note = state.empty_note();
    let window = state.window().to_vec();
    let current = state.current().cloned();
    let board_filter = state.board();
    let loading = state.status() == Status::Loading;
    let failed = state.status() == Status::Failed;
    drop(state);

    let no_card = current.is_none();
    let control = use_swipe_control();
    let apply_filter = move |applied: CardQueryBuilder| {
        let mut filter_builder = filter_builder;
        filter_builder.set(applied);
        driver.bump_filter();
    };

    rsx! {
            div { class: "screen",
                ScreenHeader {
                    back: move |()| driver.dispatch(Action::Back),
                    title: remove_cards::TITLE,
                    on_hint: move |()| swipe_hint_open.set(true),
                }

                if failed {
                    div { class: "screen-content",
                        ScreenLoadFailed { message: deck_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                    }
                } else {
                    SwipeScreenBody {
                    // From and a chip per board on their own line above the card,
                    // the current one picked. The last swipe's chips take the
                    // line's right end.
                    top: rsx! {
                    FromRow {
                        picked: board_filter,
                        on_pick: move |board: BoardFilter| {
                            driver.dispatch(Action::PickBoard(board));
                            driver.bump_filter();
                        },
                        said: (driver.said)(),
                        // The last card's Removed or Moved shows beside the empty card's own line.
                        at_end: false,
                        loading,
                    }
                    },

                    card: rsx! {
                        if !stack_empty {
                            SwipeStack {
                                control: Some(control),
                                lift: Some(lift_top),
                                faces: Some(faces),
                                ghost: true,
                                cards: window,
                                allowed: vec![
                                    Direction::Left,
                                    Direction::Right,
                                    Direction::Up,
                                    Direction::Down,
                                ],
                                entering,
                                on_swipe_left: move |_card: Card| {
                                    usage_buffer().record_swipe(Direction::Left);
                                    driver.dispatch(Action::Keep);
                                },
                                on_swipe_right: move |card: Card| {
                                    usage_buffer().record_swipe(Direction::Right);
                                    // Removal signal (delayed negative) keyed by commander + card.
                                    usage_buffer().record_removal(deck_id, card.scryfall_data.oracle_id);
                                    driver.dispatch(Action::Remove);
                                },
                                on_swipe_up: move |_card: Card| {
                                    usage_buffer().record_swipe(Direction::Up);
                                    driver.dispatch(Action::Move);
                                },
                                on_swipe_down: move |_card: Card| {
                                    driver.dispatch(Action::Undo);
                                },
                            }

                        } else if can_undo {
                            // The end of the stack: a down swipe on the ghost
                            // card undoes the last swipe, as on a card.
                            SwipeDownArea {
                                config: down_config,
                                on_down: move |()| {
                                    driver.dispatch(Action::Undo);
                                },
                                CardSkeleton { note: empty_note.map(str::to_owned) }
                            }
                        } else {
                            // Why there is no card, inside the card's own box, as deck Add says it.
                            CardSkeleton { note: empty_note.map(str::to_owned) }
                        }
                    },
                    }

                // The bottom row: the swipes' arrows over the action dock (filter, refresh, card
                // details, the deck's count), at the right.
                div { class: "swipe-bottom-row",
                    SwipeDock {
                        control,
                        buttons: REMOVE_LABELS.buttons(),
                        right_tone: REMOVE_LABELS.right_tone,
                        card_on_top: !no_card,
                        can_undo,
                        ghost: loading,
                        labeled: false,
                        on_undo: move |()| driver.dispatch(Action::Undo),
                    div { class: "action-dock",
                        DockFilter {
                            label: remove_cards::FILTER,
                            dot: !filter_builder.read().is_empty() || filter_builder.read().sort().is_some(),
                            active: !filter_builder.read().is_empty(),
                            ghost: loading,
                            onclick: move |()| filters_overlay_open.set(true),
                            on_reset: move |()| {
                                let blank = draft::plain_reset(&filter_builder.peek());
                                apply_filter(blank);
                            },
                        }
                        if loading {
                            DockButtonGhost {}
                            DockButtonGhost {}
                        } else {
                            DockAction {
                                label: remove_cards::REFRESH,
                                icon: icons::REFRESH,
                                onclick: move |()| {
                                    // Refresh rewinds the stack, which ends any entrance.
                                    entering.set(None);
                                    driver.dispatch(Action::Refresh);
                                    if filter_builder.peek().sort() == Some(CardSortKey::Random) {
                                        driver.bump_filter();
                                    }
                                },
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
                            loading,
                            open: deck_open,
                        }
                    }
                    }
                }
                }

            // Root-mounted so the bottom sheets cover the footer, the printing
            // sheet after the details sheet so it draws over it. View-only:
            // browsing printings never changes the deck (remove keys on the
            // exact scryfall_data_id).
            if let Some(card) = current {
                CardDetailsSheet {
                    on_image: move |()| {
                        let mut lift = lift_top;
                        lift.set(true);
                    },
                    faces: Some(faces),
                    open: show_details,
                    card: card.clone(),
                    on_printings: move |()| printing_open.set(true),
                }
                PrintingSheet {
                    host_screen: screen::DECK_CARD_REMOVE,
                    mode: PrintingsMode::View,
                    card,
                    open: printing_open,
                }
            }

            DeckDrawerSheet { open: deck_open, drawer: deck_drawer }
            OneTimeHintDialog { open: swipe_hint_open, hint: OneTimeHint::RemoveDeckCards }

            CardFilterPanel {
                open: filters_overlay_open,
                filter: filter_builder,
                config: SheetConfig {
                    show_format: true,
                    sources: Sources::deck(&deck_cards_for_filter.read()),
                    ..SheetConfig::default()
                },
                on_apply: apply_filter,
            }
            }
    }
}
