//! Adds: swipe through the cards a Tune run suggests for the deck.
//!
//! What the screen knows and does is `zwipe_ui::screens::tune_adds`; this file draws its state
//! and performs its effects. Its cards are an Add pile dealt only the run's adds, so an add is
//! Add's own add and its undo is Add's own undo. Right adds, left skips and down undoes, by drag
//! or the three buttons under the card. The reason sits in a box over the card with the thumbs
//! that rate it, as on Cuts, and a deck at its format's size says so in a line between the two.

use std::collections::HashMap;
use std::future::Future;
use std::time::Duration;

use components::hint::ContentHintDialog;
use components::icons::EyeIcon;
use components::swipe_stack::{SwipeDock, use_swipe_control};
use components::tune::{
    CutsDown, CutsEnd, CutsStop, CutsStopped, RUN_STEPS, ReasonBox, ReasonCharts, ReasonGhost,
};
use components::{
    ADD_LABELS, DeckDrawerSheet, DeckOpener, DockButtonGhost, Mounted, OverlayBackStack, RootModel,
    ScreenLoadFailed, SwipeLabels, ToastOptions, Toasts, use_back_online, use_mounted, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::domain::deck::{Board, DeckEntry};
use zwipe_core::http::contracts::tune::{HttpTuneRating, TuneAction};
use zwipe_ui::deck::targets;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::screens::tune_adds::{self, Action, Effect, State, View};
use zwipe_ui::screens::tune_cuts::feedback::Drafts;
use zwipe_ui::screens::tune_run::List;
use zwipe_ui::screens::{add_cards, deck_cards};
use zwipe_ui::stores::undo;
use zwipe_ui::write_repeat::{self, WriteKey, Written};

use super::add::{claims, direction};
use super::components::card_info::{CardDetailsSheet, CardSkeleton};
use super::components::flippable_card_image;
use super::components::printing_sheet::PrintingSheet;
use super::components::undo_log::UndoStore;
use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::auth::ensure_session::EnsureFresh;
use crate::inbound::components::interactions::swipe::config::SwipeConfig;
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::interactions::swipe::{SwipeDownArea, SwipeStack};
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::swipe_screen::SwipeScreenBody;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen, component, screen};
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::inbound::screens::deck::missing_deck;
use crate::outbound::timer;

/// Pixels a swipe travels to commit.
const SWIPE_DISTANCE_PX: f64 = 90.0;
/// Pixels per millisecond a flick needs to commit.
const SWIPE_SPEED_PX_PER_MS: f64 = 2.5;

/// Adds' swipes: Add's own, with no up swipe and no Synergy.
const LABELS: SwipeLabels = SwipeLabels {
    synergy: false,
    ..ADD_LABELS
}
.without_up();

/// How long a run's next reading waits.
const READ_EVERY: Duration = Duration::from_secs(1);

/// The run each deck's Adds left behind, for the session.
static LEFT: GlobalSignal<HashMap<Uuid, Uuid>> = Signal::global(HashMap::new);

/// The screen's model with the handles that perform its effects. `Copy`, so every handler and
/// task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    /// The model and its writes out, in the root, so a write that answers after the screen goes
    /// still lands.
    root: RootModel<State>,
    /// Whether the screen is still up: once it goes, only the effects a landing write needs run.
    mounted: Mounted,
    navigator: Navigator,
    toast: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    usage_buffer: Signal<UsageBuffer>,
    undo_store: UndoStore,
    /// The side the card on top enters from after an undo; the swipe stack clears it when the
    /// entrance ends.
    entering: Signal<Option<Direction>>,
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

    /// Hands the pile an answer to one of its effects.
    fn answer(self, action: add_cards::Action) {
        self.dispatch(Action::Pile(Box::new(action)));
    }

    /// Runs `write` and hands its answer to the pile, even once the screen has gone; keyed by
    /// deck and card so a card's writes reach the server in order.
    fn write(self, key: (Uuid, Uuid), write: impl Future<Output = add_cards::Action> + 'static) {
        self.root
            .write(Some(key), async move { self.answer(write.await) });
    }

    /// What a failed write toasts: `named` once the screen has gone, since no card is there to
    /// show it, else `here`.
    fn failure(self, named: Option<String>, here: impl FnOnce() -> String) -> String {
        named.filter(|_| !self.mounted.get()).unwrap_or_else(here)
    }

    /// [`add_cards::undo_failed`] of the dealt card `card_id`.
    fn undo_failed(self, card_id: Uuid) -> Option<String> {
        let model = self.root.model.peek();
        model
            .pile_state()
            .card_dealt(card_id)
            .map(|card| add_cards::undo_failed(&card.scryfall_data.name))
    }

    /// Performs one effect, feeding any answer back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        match effect {
            Effect::AskAdds { ticket, deck_id } => self.ask(ticket, deck_id),
            Effect::ReadRun {
                ticket,
                run_id,
                wait,
            } => self.read(ticket, run_id, wait),
            Effect::Record {
                run_id,
                card_id,
                action,
            } => self.record(run_id, card_id, action),
            Effect::Rate { run_id, rating } => self.rate(run_id, rating),
            Effect::FetchCard { card_id } => self.fetch_card(card_id),
            Effect::Pile(effect) => self.perform_pile(*effect),
        }
    }

    /// Performs one of the pile's effects as Add's own screen does. A dealt pile searches,
    /// skips and moves nothing, and the model sends none of what Add shows around its pile.
    fn perform_pile(self, effect: add_cards::Effect) {
        let mut undo_store = self.undo_store;
        let mut entering = self.entering;
        match effect {
            add_cards::Effect::FetchDeck { ticket, deck_id }
            | add_cards::Effect::RefreshMaybeboard { ticket, deck_id } => {
                self.fetch_deck(ticket, deck_id);
            }
            add_cards::Effect::AddCard {
                ticket,
                deck_id,
                card,
                board,
            } => self.add_card(ticket, deck_id, &card, board),
            add_cards::Effect::DeleteUndoneAdd { deck_id, card_id } => {
                self.delete_undone_add(deck_id, card_id);
            }
            add_cards::Effect::TakeUndo {
                ticket,
                deck_id,
                claim,
            } => {
                let taken = undo_store.take_newest(deck_id, |a| claims(claim, a));
                self.answer(add_cards::Action::Taken { ticket, taken });
            }
            add_cards::Effect::UndoAdd {
                ticket,
                deck_id,
                card_id,
                ..
            } => self.undo_add(ticket, deck_id, card_id),
            add_cards::Effect::RecordUndo { deck_id, action } => {
                undo_store.record(deck_id, action);
            }
            add_cards::Effect::Enter { from, .. } => {
                self.usage_buffer.peek().take_back_swipe(from);
                entering.set(Some(direction(from)));
            }
            add_cards::Effect::StopEnter(_) => entering.set(None),
            add_cards::Effect::EaseImages => flippable_card_image::reset_image_ease(),
            add_cards::Effect::Navigate(add_cards::Destination::Previous)
            | add_cards::Effect::Replace(add_cards::Destination::Previous) => {
                self.navigator.go_back();
            }
            add_cards::Effect::Navigate(add_cards::Destination::DeckList)
            | add_cards::Effect::Replace(add_cards::Destination::DeckList) => {
                self.navigator.replace(Router::DeckList {});
            }
            add_cards::Effect::Toast(raised) => ui_toast::raise(self.toast, raised),
            add_cards::Effect::OfferHint(_)
            | add_cards::Effect::Search { .. }
            | add_cards::Effect::LoadMore { .. }
            | add_cards::Effect::SkipCard { .. }
            | add_cards::Effect::UnskipCard { .. }
            | add_cards::Effect::PromoteCard { .. }
            | add_cards::Effect::UndoPromote { .. }
            | add_cards::Effect::SetFilter(_)
            | add_cards::Effect::Rerun
            | add_cards::Effect::ParkFilter { .. }
            | add_cards::Effect::PileEnd { .. }
            | add_cards::Effect::Confirm(_)
            | add_cards::Effect::Quiet(_) => {}
        }
    }

    /// Fetches the deck. The page says a first load that failed. A deck already on it stays
    /// there, so a refresh toasts, and so does a gone deck, which leaves for the deck list.
    fn fetch_deck(self, ticket: Ticket, deck_id: Uuid) {
        let authed = self.authed;
        let said = if self.root.model.peek().pile_state().is_deck_loaded() {
            |_: &ClientError| false
        } else {
            |e: &ClientError| !e.is_deck_gone()
        };
        spawn(async move {
            // This deck's writes out land first, so the reply holds them, unless one stalls.
            ::components::writes_settled(deck_id, timer::sleep(::components::SETTLE_WAIT)).await;
            let deck = authed
                .try_run_on_page("load_deck_context", said, |c, s| async move {
                    c.fetch_deck(deck_id, &s).await
                })
                .await;
            self.answer(missing_deck::settle(
                deck,
                |deck| add_cards::Action::DeckLoaded {
                    ticket,
                    deck: Box::new(deck),
                },
                add_cards::Action::Gone { ticket },
                add_cards::Action::Failed { ticket },
            ));
        });
    }

    /// Creates one copy of `card` on `board`.
    fn add_card(self, ticket: Ticket, deck_id: Uuid, card: &Card, board: Board) {
        let authed = self.authed;
        let request = add_cards::add_request(card, board);
        let card_id = card.scryfall_data.id;
        let key = WriteKey::add(deck_id, card_id);
        let sent = request.clone();
        let failed = Some(add_cards::add_failed(&card.scryfall_data.name, board));
        self.write((deck_id, card_id), async move {
            let say = |e: &ClientError| self.failure(failed, || e.to_user_message());
            let added = authed
                .run_add("add_card", key, deck_id, &sent, say, |c, s| async move {
                    c.create_deck_card(deck_id, &request, &s).await
                })
                .await;
            let deck_card = match added {
                Written::Done(deck_card) => Some(deck_card),
                // A lost earlier try added it: the deck holds the row that request made.
                Written::LandedEarlier => write_repeat::landed_deck_card(deck_id, &sent),
                Written::AlreadyIn => return add_cards::Action::AlreadyIn { ticket },
                Written::Failed => None,
            };
            match deck_card {
                Some(deck_card) => add_cards::Action::Added {
                    ticket,
                    deck_card: Box::new(deck_card),
                },
                None => add_cards::Action::Failed { ticket },
            }
        });
    }

    /// Deletes a card whose add was undone while it was out.
    fn delete_undone_add(self, deck_id: Uuid, card_id: Uuid) {
        let authed = self.authed;
        let failed = self.undo_failed(card_id);
        self.write((deck_id, card_id), async move {
            let deleted = authed
                .try_run_saying(
                    "undo_add",
                    |e| self.failure(failed, || e.user_message_or(undo::UNDO_FAILED)),
                    |c, s| async move { c.delete_undone_deck_card(deck_id, card_id, &s).await },
                )
                .await;
            let add = add_cards::Reversal::Add(card_id);
            match deleted {
                Ok(()) => add_cards::Action::Reversed(add),
                Err(_) => add_cards::Action::ReversalRefused(add),
            }
        });
    }

    /// Undoes an add: refreshes the session, then deletes the card. A refresh that fails answers
    /// [`add_cards::Action::NotSent`], which takes the undo back; a delete that fails leaves the
    /// swipe standing. Either toasts.
    fn undo_add(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        let Self {
            toast,
            session,
            client,
            usage_buffer,
            ..
        } = self;
        let failed = self.undo_failed(card_id);
        self.write((deck_id, card_id), async move {
            let fresh = match session.ensure_fresh(client).await {
                Ok(fresh) => fresh,
                Err(e) => {
                    usage_buffer.peek().report_error(
                        screen::DECK_CARD_ADD,
                        component::NONE,
                        "undo_add",
                        &e,
                    );
                    let said = self.failure(failed, || e.to_user_message());
                    toast.error(components::carry_title(&said), ToastOptions::default());
                    return add_cards::Action::NotSent { ticket };
                }
            };
            let http = client.peek().clone();
            match http.delete_undone_deck_card(deck_id, card_id, &fresh).await {
                Ok(()) => add_cards::Action::Landed { ticket },
                Err(e) => {
                    tracing::warn!("undo_add failed: {e}");
                    let said = self.failure(failed, || undo::UNDO_FAILED.to_owned());
                    toast.error(components::carry_title(&said), ToastOptions::default());
                    add_cards::Action::Failed { ticket }
                }
            }
        });
    }

    /// Fetches a card the run suggests.
    fn fetch_card(self, card_id: Uuid) {
        let client = self.client;
        spawn(async move {
            let http = client.peek().clone();
            self.dispatch(match http.fetch_card(card_id).await {
                Ok(card) => Action::Fetched(Box::new(card)),
                Err(_) => Action::FetchFailed { card_id },
            });
        });
    }

    /// Asks the server for the deck's adds.
    fn ask(self, ticket: Ticket, deck_id: Uuid) {
        let authed = self.authed;
        spawn(async move {
            let reply = authed
                .try_run_quiet(
                    "tune_adds",
                    |c, s| async move { c.tune_adds(deck_id, &s).await },
                )
                .await;
            self.dispatch(match reply {
                Ok(reply) => Action::Asked {
                    ticket,
                    reply: Box::new(reply),
                },
                Err(_) => Action::AskFailed { ticket },
            });
        });
    }

    /// Reads the run, a second on when `wait`.
    fn read(self, ticket: Ticket, run_id: Uuid, wait: bool) {
        let authed = self.authed;
        spawn(async move {
            if wait {
                timer::sleep(READ_EVERY).await;
            }
            let run = authed
                .try_run_quiet(
                    "tune_run",
                    |c, s| async move { c.tune_run(run_id, &s).await },
                )
                .await;
            self.dispatch(match run {
                Ok(run) => Action::Read {
                    ticket,
                    run: Box::new(run),
                },
                Err(e) => Action::ReadFailed {
                    ticket,
                    gone: matches!(e, ClientError::NotFound(_)),
                    answered: !matches!(e, ClientError::Network(_)),
                },
            });
        });
    }

    /// Tells the server what the player did with an add, even once the screen has gone. A
    /// failure changes nothing here.
    fn record(self, run_id: Uuid, card_id: Uuid, action: TuneAction) {
        let authed = self.authed;
        self.root.write(None, async move {
            let _unsent = authed
                .try_run_quiet("tune_event", |c, s| async move {
                    c.record_tune_event(run_id, card_id, action, &s).await
                })
                .await;
        });
    }

    /// Tells the server what the player thought of an add, even once the screen has gone, and
    /// tells the model whether the server took it. The model is written directly: the answer
    /// asks for nothing, and it may land after the screen left.
    fn rate(self, run_id: Uuid, rating: HttpTuneRating) {
        let authed = self.authed;
        let card_id = rating.scryfall_data_id;
        self.root.write(None, async move {
            let sent = authed
                .try_run_quiet("tune_rating", |c, s| async move {
                    c.rate_tune_cut(run_id, rating, &s).await
                })
                .await;
            let mut model = self.root.model;
            let _nothing = model.write().update(Action::Rated {
                card_id,
                accepted: sent.is_ok(),
            });
        });
    }
}

/// The Adds screen for `deck_id`, mounted afresh for each deck.
#[component]
pub fn TuneAdds(deck_id: Uuid) -> Element {
    rsx! {
        components::Remount { id: "{deck_id}", TuneAddsFor { deck_id } }
    }
}

/// [`TuneAdds`] for one deck: every hook in it belongs to `deck_id`.
#[component]
fn TuneAddsFor(deck_id: Uuid) -> Element {
    let navigator = use_navigator();
    let root = RootModel::use_new(State::new);
    let driver = Driver {
        root,
        mounted: use_mounted(),
        navigator,
        toast: use_toast(),
        // Adds runs Add's pile, so its requests report under Add's screen.
        authed: use_authed(Screen::Deck(DeckScreen::CardAdd)),
        session: use_context(),
        client: use_context(),
        usage_buffer: use_context(),
        undo_store: use_context(),
        entering: use_signal(|| None),
    };
    let model = root.model;
    // A deck load that failed offline goes again once the connection is back.
    use_back_online(Callback::new(move |()| {
        if model.peek().view() == View::DeckFailed {
            driver.dispatch(Action::Retry);
        }
    }));
    // Each deck card's image shines as its copy is.
    components::use_pile_finishes(move || {
        components::copy_finishes(model.read().pile_state().entries())
    });
    let usage_buffer = driver.usage_buffer;
    let entering = driver.entering;
    // Reads the run this deck's Adds left behind, if any; leaving parks it again.
    use_hook(move || {
        let run_id = LEFT.write().remove(&deck_id);
        driver.dispatch(Action::Open { deck_id, run_id });
    });
    use_drop(move || {
        if let Ok(state) = model.try_peek()
            && let Some(run_id) = state.left()
        {
            LEFT.write().insert(deck_id, run_id);
        }
        *RUN_STEPS.write() = None;
        root.leave();
    });
    // The header's rule draws the run's steps while it runs and as it ends; a run that failed
    // gives the header its plain rule back.
    use_effect(move || {
        let state = model.read();
        let steps = state
            .steps()
            .filter(|steps| state.running() || steps.iter().all(|step| step.done));
        drop(state);
        if *RUN_STEPS.peek() != steps {
            *RUN_STEPS.write() = steps;
        }
    });

    let show_details = use_signal(|| false);
    // The dock's Image button asks the stack to lift its top card.
    let lift_top = use_signal(|| false);
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let mut printing_open = use_signal(|| false);
    let deck_open = use_signal(|| false);
    let mut hint_open = use_signal(|| false);
    let drafts = use_signal(Drafts::default);
    let control = use_swipe_control();
    // With no card up, a down swipe on the ghost or the end undoes, as on a card.
    let down_config = SwipeConfig::new(
        vec![Direction::Down],
        SWIPE_DISTANCE_PX,
        SWIPE_SPEED_PX_PER_MS,
    );
    let back = move |()| navigator.go_back();
    let mut overlays: OverlayBackStack = use_context();
    // With the keyboard up the reason box doesn't cover the header, so its Back shuts the box
    // first.
    let header_back = move |()| {
        if !overlays.close_top() {
            navigator.go_back();
        }
    };

    let deck_drawer = use_memo(move || model.read().drawer());
    let state = model.read();
    let view = state.view();
    let current = state.current().cloned();
    let window = state.window().to_vec();
    let loading = state.pile_state().deck_loading();
    let can_undo = state.can_undo();
    let status_line = state.status_line();
    let count = state.count().map(|(at, of)| format!("{at}/{of}"));
    let added_rows = state.added_rows();
    let currency = (state.pile_state().profile())
        .and_then(|profile| profile.price_target_currency)
        .unwrap_or_default();
    // The charts a reason points at read the deck as the swipes have left it.
    let charts = state.current().is_some().then(|| {
        let pile = state.pile_state();
        let entries: Vec<DeckEntry> = pile.entries().cloned().collect();
        let metrics = DeckMetrics::from_entries_and_command_zone(&entries, pile.command_zone());
        let bars = pile
            .profile()
            .map(|profile| targets::target_bars(profile, Some(&metrics)));
        (metrics, bars)
    });
    let rating = state.rating();
    drop(state);
    let (add, full) = match &view {
        View::Card { add, full } => (Some(add.as_ref().clone()), full.clone()),
        View::Waiting
        | View::DeckFailed
        | View::Failed
        | View::Down
        | View::Stopped(_)
        | View::NoAdds
        | View::End { .. } => (None, None),
    };
    let card_shown = current.is_some() && add.is_some();
    let card_name = current
        .as_ref()
        .map_or_else(String::new, |card| card.scryfall_data.name.clone());
    let offers_cuts = view.offers_cuts();
    // What stands in the card's place when no card does.
    let stand_in = match view.clone() {
        View::Card { .. } | View::Waiting | View::DeckFailed => rsx! {
            CardSkeleton {}
        },
        View::Failed => rsx! {
            CutsStop {
                heading: tune_adds::DID_NOT_FINISH,
                action: tune_adds::RETRY,
                on_action: move |()| driver.dispatch(Action::Retry),
            }
        },
        View::Down => rsx! {
            CutsDown { on_done: back }
        },
        View::Stopped(why) => rsx! {
            CutsStopped { why, on_back: back }
        },
        View::NoAdds => rsx! {
            CutsStop {
                heading: tune_adds::NO_ADDS,
                action: tune_adds::DONE,
                on_action: back,
            }
        },
        View::End { added, full } => rsx! {
            CutsEnd {
                heading: tune_adds::added_count(added),
                rows: added_rows,
                slots: full,
                currency,
                on_cuts: offers_cuts.then(|| EventHandler::new(move |()| {
                    navigator.replace(Router::TuneCuts { deck_id });
                })),
                on_done: back,
            }
        },
    };

    rsx! {
        div { class: "screen",
            ScreenHeader {
                back: header_back,
                title: tune_adds::TITLE,
                title_count: count,
                on_hint: move |()| hint_open.set(true),
            }

            if view == View::DeckFailed {
                div { class: "screen-content",
                    ScreenLoadFailed { message: deck_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                }
            } else {
                SwipeScreenBody {
                    // The reason, or the box that holds its place and says what the run is doing,
                    // then the line a full deck gets.
                    top: rsx! {
                        div { class: "cuts-top",
                            if let Some(add) = add {
                                ReasonBox {
                                    id: "{add.scryfall_data_id}",
                                    name: card_name,
                                    reason: add.reason,
                                    rated: add.rated,
                                    given: add.verdict,
                                    list: List::Adds,
                                    rating,
                                    drafts,
                                    charted: charts.is_some() && !add.charts.is_empty(),
                                    on_more: move |()| driver.dispatch(Action::More),
                                    on_rate: move |sent| driver.dispatch(Action::Rate(sent)),
                                    if let Some((metrics, bars)) = charts {
                                        ReasonCharts { charts: add.charts, metrics, targets: bars }
                                    }
                                }
                            } else if view == View::Waiting {
                                ReasonGhost { status: status_line }
                            }
                            if let Some(full) = full {
                                p { class: "cuts-stop-line", "{full}" }
                            }
                        }
                    },
                    card: rsx! {
                        if card_shown {
                            SwipeStack {
                                control: Some(control),
                                lift: Some(lift_top),
                                faces: Some(faces),
                                ghost: true,
                                cards: window,
                                allowed: vec![Direction::Left, Direction::Right, Direction::Down],
                                entering,
                                on_swipe_left: move |_card: Card| {
                                    usage_buffer().record_swipe(Direction::Left);
                                    driver.dispatch(Action::Skip);
                                },
                                on_swipe_right: move |_card: Card| {
                                    usage_buffer().record_swipe(Direction::Right);
                                    driver.dispatch(Action::Add);
                                },
                                // Up isn't among the swipes Adds allows.
                                on_swipe_up: move |_card: Card| {},
                                on_swipe_down: move |_card: Card| driver.dispatch(Action::Undo),
                            }
                        } else if can_undo {
                            SwipeDownArea {
                                config: down_config,
                                on_down: move |()| driver.dispatch(Action::Undo),
                                {stand_in}
                            }
                        } else {
                            {stand_in}
                        }
                    },
                }

                // The swipe buttons are off until a card is there; the rest of the dock stays live.
                div { class: "swipe-bottom-row",
                    SwipeDock {
                        control,
                        buttons: LABELS.buttons(),
                        right_tone: LABELS.right_tone,
                        card_on_top: card_shown,
                        can_undo,
                        labeled: false,
                        on_undo: move |()| driver.dispatch(Action::Undo),
                        div { class: "action-dock",
                            if loading {
                                DockButtonGhost {}
                            } else {
                                button {
                                    class: "action-dock-btn",
                                    "aria-label": "Card details",
                                    disabled: !card_shown,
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

            // Root-mounted so the sheets cover the dock, the printing sheet after the details
            // sheet so it draws over it.
            if let Some(card) = current.filter(|_| card_shown) {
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
                    host_screen: screen::DECK_CARD_ADD,
                    mode: PrintingsMode::View,
                    card,
                    open: printing_open,
                }
            }

            DeckDrawerSheet { open: deck_open, drawer: deck_drawer }
            ContentHintDialog { open: hint_open, content: tune_adds::adds_hint() }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_headers_back_shuts_an_open_box_before_it_leaves() {
        let source = include_str!("adds.rs");
        let (screen, _) = source.split_once("#[cfg(test)]").unwrap();
        assert!(screen.contains("back: header_back,"));
        assert!(
            screen.contains("if !overlays.close_top() {\n            navigator.go_back();"),
            "the page is left only with nothing open over it"
        );
    }

    #[test]
    fn a_visit_reads_the_run_the_last_one_left_and_parks_it_again() {
        let source = include_str!("adds.rs");
        let (screen, _) = source.split_once("#[cfg(test)]").unwrap();
        assert!(
            screen.contains(
                "let run_id = LEFT.write().remove(&deck_id);\n        driver.dispatch(Action::Open { deck_id, run_id });"
            ),
            "the run left behind opens the screen, so no second run is asked for"
        );
        assert!(
            screen.contains("LEFT.write().insert(deck_id, run_id);"),
            "leaving parks the run"
        );
    }
}
