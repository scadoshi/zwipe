//! Adds: swipe through the cards a Tune run suggests for the deck.
//!
//! What the screen knows and does is `zwipe_ui::screens::tune_adds`; this file draws its state
//! and performs its effects. Its cards are an Add pile dealt only the run's adds, so an add is
//! Add's own add and its undo is Add's own undo. Right adds, left skips and down undoes, by
//! drag, the arrow keys or the three buttons under the card. The reason sits in a box over the
//! card with the thumbs that rate it, as on Cuts, and a deck at its format's size says so in a
//! line between the two.

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::time::Duration;

use components::hint::ContentHintDialog;
use components::keys::use_undo_key;
use components::swipe_stack::{
    Swipe, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::tune::{
    CutsDown, CutsEnd, CutsStop, CutsStopped, RUN_STEPS, ReasonBox, ReasonCharts, ReasonGhost,
};
use components::{
    ADD_LABELS, CardGhost, DeckDrawerSheet, DeckOpener, DockEye, Mounted, RootModel,
    ScreenLoadFailed, SwipeLabels, reset_image_ease, share_face, use_back_online, use_details_eye,
    use_mounted,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{ToastOptions, Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::domain::deck::{Board, DeckEntry};
use zwipe_core::http::contracts::tune::{HttpTuneRating, TuneAction};
use zwipe_ui::deck::targets;
use zwipe_ui::deck::view::DeckView;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::screens::tune_adds::{self, Action, Effect, State, View};
use zwipe_ui::screens::tune_cuts::feedback::Drafts;
use zwipe_ui::screens::tune_run::List;
use zwipe_ui::screens::{add_cards, deck_cards};
use zwipe_ui::stack;
use zwipe_ui::stores::undo;
use zwipe_ui::telemetry::SharedUsageBuffer;
use zwipe_ui::write_repeat::{self, WriteKey, Written};

use super::{SwipeDeckDrawer, SwipeDetails, use_deck_drawer_place};
use crate::inbound::card_stores::CardStores;
use crate::inbound::cards::card_info::CardDetailsSheet;
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::swipe_screen::{SwipeBottomRow, SwipeScreenBody};
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::shortcuts::ShortcutsScreen;
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::screens::not_found::{DeckMissing, deck_missing};
use crate::inbound::session::ensure_fresh::ensure_fresh;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;
use crate::outbound::timer;

/// The swipe directions Adds takes.
const SWIPES: [Swipe; 3] = [Swipe::Left, Swipe::Right, Swipe::Down];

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
    root: RootModel<State>,
    /// Whether the screen is still up: once it goes, only the effects a landing write needs run.
    mounted: Mounted,
    navigator: Navigator,
    toasts: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    usage: Signal<SharedUsageBuffer>,
    stores: CardStores,
    /// The side the card on top enters from after an undo, until the stack says it is in.
    entering: Signal<Option<stack::Direction>>,
    /// Whether the server has no such deck, which the screen then says in place of the swipes.
    missing: Signal<bool>,
    /// The cards whose undone add has landed and whose delete is out.
    undone_out: Signal<HashSet<Uuid>>,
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
        let mut undo = self.stores.undo;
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
                let taken = undo.write().take_newest(deck_id, |a| claim.matches(a));
                self.answer(add_cards::Action::Taken { ticket, taken });
            }
            add_cards::Effect::UndoAdd {
                ticket,
                deck_id,
                card_id,
                ..
            } => self.undo_add(ticket, deck_id, card_id),
            add_cards::Effect::RecordUndo { deck_id, action } => {
                undo.write().push(deck_id, action);
            }
            add_cards::Effect::Enter { from, .. } => {
                self.usage.peek().take_back_swipe(from.into());
                entering.set(Some(from));
            }
            add_cards::Effect::StopEnter(_) => entering.set(None),
            add_cards::Effect::EaseImages => reset_image_ease(),
            add_cards::Effect::Navigate(add_cards::Destination::Previous)
            | add_cards::Effect::Replace(add_cards::Destination::Previous) => {
                self.navigator.go_back();
            }
            add_cards::Effect::Navigate(add_cards::Destination::DeckList)
            | add_cards::Effect::Replace(add_cards::Destination::DeckList) => {
                self.navigator.replace(Route::DeckList {});
            }
            add_cards::Effect::Toast(raised) => toast::raise(self.toasts, &raised),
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

    /// Fetches the deck. A deck the server doesn't have shows on the screen, and so does a
    /// first load that failed; a later failure toasts.
    fn fetch_deck(self, ticket: Ticket, deck_id: Uuid) {
        let authed = self.authed;
        let mut missing = self.missing;
        let first = !self.root.model.peek().pile_state().is_deck_loaded();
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
            self.answer(match deck {
                Ok(deck) => add_cards::Action::DeckLoaded {
                    ticket,
                    deck: Box::new(deck),
                },
                Err(e) => {
                    if deck_missing(&e) {
                        missing.set(true);
                    }
                    add_cards::Action::Failed { ticket }
                }
            });
        });
    }

    /// Creates one copy of `card` on `board`.
    fn add_card(self, ticket: Ticket, deck_id: Uuid, card: &Card, board: Board) {
        let authed = self.authed;
        let request = add_cards::add_request(card, board);
        // Added again, the card stays: a page that goes now must not delete it.
        let mut undone_out = self.undone_out;
        undone_out.write().remove(&card.scryfall_data.id);
        let card_id = card.scryfall_data.id;
        let key = WriteKey::add(deck_id, card_id);
        let sent = request.clone();
        let failed = add_cards::add_failed(&card.scryfall_data.name, board);
        self.write((deck_id, card_id), async move {
            let added = authed
                .run_add(
                    "add_card",
                    key,
                    deck_id,
                    &sent,
                    &failed,
                    |c, s| async move { c.create_deck_card(deck_id, &request, &s).await },
                )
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
        let mut undone_out = self.undone_out;
        if let Ok(mut out) = undone_out.try_write() {
            out.insert(card_id);
        }
        self.write((deck_id, card_id), async move {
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
            let add = add_cards::Reversal::Add(card_id);
            match deleted {
                Ok(()) => add_cards::Action::Reversed(add),
                Err(_) => add_cards::Action::ReversalRefused(add),
            }
        });
    }

    /// Hands the browser a delete for each undone add of `deck_id` the server may still hold, as
    /// the page goes.
    #[cfg(target_arch = "wasm32")]
    fn send_undone(self, deck_id: Uuid) {
        let Some(session) = telemetry::usable(self.session.peek().clone(), chrono::Utc::now())
        else {
            return;
        };
        let mut cards = self.undone_out.peek().clone();
        cards.extend(self.root.model.peek().pile_state().undone_adds_out());
        for card_id in cards {
            let request = self
                .client
                .peek()
                .delete_undone_deck_card_request(deck_id, card_id, &session);
            if let Ok(request) = request
                && let Err(e) = crate::outbound::leaving::fetch(&request)
            {
                tracing::warn!("an undone add not taken back on leaving: {e:?}");
            }
        }
    }

    /// Undoes an add: refreshes the session, then deletes the card. A refresh that fails toasts
    /// and answers [`add_cards::Action::NotSent`]; a delete that fails toasts the undo's own
    /// failure.
    fn undo_add(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        let Self {
            toasts,
            session,
            client,
            ..
        } = self;
        self.write((deck_id, card_id), async move {
            let fresh = match ensure_fresh(session, client).await {
                Ok(fresh) => fresh,
                Err(e) => {
                    toasts.error(
                        components::carry_title(&e.to_user_message()),
                        ToastOptions::default(),
                    );
                    return add_cards::Action::NotSent { ticket };
                }
            };
            let http = client.peek().clone();
            match http.delete_undone_deck_card(deck_id, card_id, &fresh).await {
                Ok(()) => add_cards::Action::Landed { ticket },
                Err(e) => {
                    tracing::warn!("undo failed: {e}");
                    toasts.error(
                        components::carry_title(undo::UNDO_FAILED),
                        ToastOptions::default(),
                    );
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
    let usage = telemetry::use_usage();
    let navigator = use_navigator();
    let root = RootModel::use_new(State::new);
    let driver = Driver {
        root,
        mounted: use_mounted(),
        navigator,
        toasts: use_toast(),
        authed: use_authed(),
        session: use_context(),
        client: use_context(),
        usage,
        stores: use_context(),
        entering: use_signal(|| None),
        missing: use_signal(|| false),
        undone_out: use_signal(HashSet::new),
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
    // Reads the run this deck's Adds left behind, if any; leaving parks it again.
    use_hook(move || {
        let run_id = LEFT.write().remove(&deck_id);
        driver.dispatch(Action::Open { deck_id, run_id });
    });
    use_drop(move || {
        if let Some(run_id) = model.peek().left() {
            LEFT.write().insert(deck_id, run_id);
        }
        *RUN_STEPS.write() = None;
        root.leave();
    });
    // A reload or a closed tab drops no component and never hears an add's answer, so the page
    // sends the undone adds' deletes as it goes. Sent twice, the second finds no card.
    #[cfg(target_arch = "wasm32")]
    use_hook(move || {
        std::rc::Rc::new(crate::outbound::leaving::on_leave(move || {
            driver.send_undone(deck_id);
        }))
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
    let eye = use_details_eye(show_details);
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let mut printing_open = use_signal(|| false);
    let mut hint_open = use_signal(|| false);
    let drafts = use_signal(Drafts::default);
    let mut entering = driver.entering;
    let control = use_swipe_control();
    use_offer_shortcuts(ShortcutsScreen::Swipe(LABELS));

    let card_on_top = move || model.peek().current().is_some();
    let undo = move || driver.dispatch(Action::Undo);
    use_swipe_keys_or_undo(
        control,
        SWIPES.to_vec(),
        Callback::new(move |()| card_on_top()),
        Callback::new(move |()| undo()),
    );
    use_undo_key(Callback::new(move |()| undo()));

    // A committed swipe: telemetry first, then the model.
    let on_swipe = move |(swipe, _card): (Swipe, Card)| {
        usage.peek().record_swipe(swipe.into());
        driver.dispatch(match swipe {
            Swipe::Left | Swipe::Up => Action::Skip,
            Swipe::Right => Action::Add,
            Swipe::Down => Action::Undo,
        });
    };
    let back_to_deck = move |()| {
        navigator.replace(Route::ViewDeck {
            deck_id,
            view: Some(DeckView::Cards),
        });
    };

    let (deck_column, deck_open) = use_deck_drawer_place();
    let deck_drawer = use_memo(move || model.read().drawer());
    let state = model.read();
    let view = state.view();
    let current = state.current().cloned();
    let next = state.pile_state().next().cloned();
    let window = state.window().to_vec();
    let loading = state.pile_state().deck_loading();
    let can_undo = state.can_undo();
    let status_line = state.status_line();
    let added_rows = state.added_rows();
    let count = state.count().map(|(at, of)| format!("{at}/{of}"));
    let fill = state.pile_state().fill();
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
    let currency = (state.pile_state().profile())
        .and_then(|profile| profile.price_target_currency)
        .unwrap_or_default();
    let rating = state.rating();
    drop(state);
    if (driver.missing)() {
        return rsx! {
            DeckMissing {}
        };
    }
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

    rsx! {
        ScreenFrame {
            title: tune_adds::TITLE,
            title_count: count.clone(),
            // Beside the deck's column the column holds the title's place, as on Add.
            titled: deck_column && view != View::DeckFailed,
            on_hint: move |()| hint_open.set(true),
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
                                    charted: !deck_column && charts.is_some() && !add.charts.is_empty(),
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
                        match view {
                            View::Card { .. } if card_shown => rsx! {
                                SwipeStack {
                                    cards: window,
                                    allowed: SWIPES.to_vec(),
                                    control,
                                    entering: entering(),
                                    on_entered: move |()| entering.set(None),
                                    on_swipe,
                                    faces,
                                    ghost: true,
                                }
                            },
                            View::Card { .. } | View::Waiting | View::DeckFailed => rsx! {
                                CardGhost {}
                            },
                            View::Failed => rsx! {
                                CutsStop {
                                    heading: tune_adds::DID_NOT_FINISH,
                                    action: tune_adds::RETRY,
                                    on_action: move |()| driver.dispatch(Action::Retry),
                                }
                            },
                            View::Down => rsx! {
                                CutsDown { on_done: back_to_deck }
                            },
                            View::Stopped(why) => rsx! {
                                CutsStopped { why, on_back: back_to_deck }
                            },
                            View::NoAdds => rsx! {
                                CutsStop {
                                    heading: tune_adds::NO_ADDS,
                                    action: tune_adds::DONE,
                                    on_action: back_to_deck,
                                }
                            },
                            View::End { added, full } => rsx! {
                                CutsEnd {
                                    heading: tune_adds::added_count(added),
                                    rows: added_rows,
                                    slots: full,
                                    currency,
                                    on_cuts: offers_cuts.then(|| EventHandler::new(move |()| {
                                        navigator.replace(Route::TuneCuts { deck_id });
                                    })),
                                    on_done: back_to_deck,
                                }
                            },
                        }
                    },
                    if deck_column {
                        SwipeDeckDrawer { drawer: deck_drawer, count }
                    }
                    SwipeDetails {
                        card: current.clone().filter(|_| card_shown),
                        next,
                        loading,
                        on_printings: move |()| printing_open.set(true),
                        on_image: move |()| control.lift(),
                        faces: Some(faces),
                    }
                }
                // The swipe buttons are off until a card is there; the rest of the dock stays live.
                SwipeBottomRow {
                    SwipeDock {
                        control,
                        buttons: LABELS.buttons(),
                        right_tone: LABELS.right_tone,
                        card_on_top: card_shown,
                        can_undo,
                        on_undo: move |()| undo(),
                        div { class: "action-dock",
                            DockEye { eye, disabled: !card_shown, ghost: loading }
                            if !deck_column {
                                DeckOpener { fill, loading, open: deck_open }
                            }
                        }
                    }
                }
            }
        }
        if let Some(card) = current.filter(|_| card_shown) {
            CardDetailsSheet {
                on_image: move |_| control.lift(),
                open: show_details,
                card: card.clone(),
                on_printings: move |()| printing_open.set(true),
                face: faces.read().get(&card.scryfall_data.id).copied().unwrap_or(0),
                on_face_change: share_face(Some(faces), card.scryfall_data.id),
            }
            PrintingSheet {
                card,
                open: printing_open,
                mode: PrintingsMode::View,
            }
        }
        if !deck_column {
            DeckDrawerSheet { open: deck_open, drawer: deck_drawer }
        }
        ContentHintDialog { open: hint_open, content: tune_adds::adds_hint() }
    }
}
