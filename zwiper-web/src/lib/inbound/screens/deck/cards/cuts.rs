//! Cuts: swipe through the few cards a Tune run says the deck would miss least.
//!
//! What the screen knows and does is `zwipe_ui::screens::tune_cuts`; this file draws its state
//! and performs its effects. Its cards are a Remove pile dealt only the run's cuts, so a cut is
//! Remove's own remove and every pile effect runs through the `Pile` Remove uses. Right cuts,
//! left keeps and down undoes, by drag, the arrow keys or the three buttons under the card. The
//! reason sits in a bubble over the card and opens whole in a modal.

use std::collections::HashMap;
use std::time::Duration;

use components::hint::ContentHintDialog;
use components::keys::use_undo_key;
use components::swipe_stack::{
    Swipe, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::tune::{
    CutsDown, CutsEnd, CutsNoCuts, CutsStop, CutsStopped, RUN_STEPS, ReasonBubble, ReasonCharts,
    ReasonGhost, ReasonModal,
};
use components::{
    CUTS_LABELS, CardGhost, DeckDrawerSheet, DeckOpener, DockEye, RootModel, ScreenLoadFailed,
    share_face, use_back_online, use_details_eye, use_mounted,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::use_toast;
use uuid::Uuid;
use zwipe_client::ClientError;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::http::contracts::tune::{HttpTuneRating, TuneAction};
use zwipe_ui::deck::targets;
use zwipe_ui::deck::view::DeckView;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::screens::tune_cuts::feedback::Drafts;
use zwipe_ui::screens::tune_cuts::{self, Action, Effect, Kind, Left, State, View};
use zwipe_ui::screens::{deck_cards, remove_cards};

use super::pile::Pile;
use super::{SwipeDeckDrawer, SwipeDetails, use_deck_drawer_place};
use crate::inbound::card_stores::CardStores;
use crate::inbound::cards::card_info::CardDetailsSheet;
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::swipe_screen::{SwipeBottomRow, SwipeScreenBody};
use crate::inbound::chrome::authed::use_authed;
use crate::inbound::chrome::shortcuts::ShortcutsScreen;
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::router::Route;
use crate::inbound::screens::not_found::DeckMissing;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;
use crate::outbound::timer;

/// The swipe directions Cuts takes.
const SWIPES: [Swipe; 3] = [Swipe::Left, Swipe::Right, Swipe::Down];

/// How long a run's next reading waits.
const READ_EVERY: Duration = Duration::from_secs(1);

/// What each deck's Cuts left behind, for the session: a run under way, cuts undecided, or a
/// finished list with swipes still to undo.
static LEFT: GlobalSignal<HashMap<Uuid, Left>> = Signal::global(HashMap::new);

/// The screen's model with the handles that perform its effects. `Copy`, so every handler and
/// task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    root: RootModel<State>,
    /// The pile's writes, undo log and deck fetch.
    pile: Pile<State>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.root.model;
        let effects = model.write().update(action);
        for effect in effects {
            if self.pile.mounted.get() || effect.outlives_screen() {
                self.perform(effect);
            }
        }
    }

    /// Performs one effect, feeding any answer back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        match effect {
            Effect::AskCuts { ticket, deck_id } => self.ask(ticket, deck_id),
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
            Effect::Pile(effect) => {
                let answer = move |action| self.dispatch(Action::Pile(Box::new(action)));
                // The model sends none of what Remove's own screen shows around its pile.
                let _chrome = self.pile.perform(effect, answer);
            }
        }
    }

    /// Fetches a card the end's list shows and the visit never held. A failure says nothing:
    /// its row stays a ghost.
    fn fetch_card(self, card_id: Uuid) {
        let client = self.pile.client;
        spawn(async move {
            let http = client.peek().clone();
            if let Ok(card) = http.fetch_card(card_id).await {
                self.dispatch(Action::Fetched(Box::new(card)));
            }
        });
    }

    /// Asks the server for the deck's cuts.
    fn ask(self, ticket: Ticket, deck_id: Uuid) {
        let authed = self.pile.authed;
        spawn(async move {
            let reply = authed
                .try_run_quiet(
                    "tune_cuts",
                    |c, s| async move { c.tune_cuts(deck_id, &s).await },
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
        let authed = self.pile.authed;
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
                },
            });
        });
    }

    /// Tells the server what the player did with a cut, even once the screen has gone. A failure
    /// changes nothing here.
    fn record(self, run_id: Uuid, card_id: Uuid, action: TuneAction) {
        let authed = self.pile.authed;
        self.root.write(None, async move {
            let _unsent = authed
                .try_run_quiet("tune_event", |c, s| async move {
                    c.record_tune_event(run_id, card_id, action, &s).await
                })
                .await;
        });
    }

    /// Tells the server what the player thought of a cut, even once the screen has gone, and
    /// tells the model whether the server took it. The model is written directly: the answer
    /// asks for nothing, and it may land after the screen left.
    fn rate(self, run_id: Uuid, rating: HttpTuneRating) {
        let authed = self.pile.authed;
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

/// The Cuts screen for `deck_id`, mounted afresh for each deck.
#[component]
pub fn TuneCuts(deck_id: Uuid) -> Element {
    rsx! {
        components::Remount { id: "{deck_id}", TuneCutsFor { deck_id } }
    }
}

/// [`TuneCuts`] for one deck: every hook in it belongs to `deck_id`.
#[component]
fn TuneCutsFor(deck_id: Uuid) -> Element {
    let stores: CardStores = use_context();
    let usage = telemetry::use_usage();
    let navigator = use_navigator();
    let root = RootModel::use_new(State::new);
    let driver = Driver {
        root,
        pile: Pile {
            root,
            state_of: State::pile_state,
            mounted: use_mounted(),
            navigator,
            toasts: use_toast(),
            authed: use_authed(),
            session: use_context(),
            client: use_context(),
            usage,
            stores,
            entering: use_signal(|| None),
            missing: use_signal(|| false),
            // A cut refused because the card already left the deck moves on to the next cut,
            // which is what the player asked for.
            unsaid: ClientError::is_deck_card_gone,
        },
    };
    let pile_action = move |action| driver.dispatch(Action::Pile(Box::new(action)));
    use_back_online(Callback::new(move |()| {
        pile_action(remove_cards::Action::Online);
    }));
    let model = root.model;
    // Opens on what this deck's Cuts left behind, if anything; leaving parks it again.
    use_hook(move || {
        let left = LEFT.write().remove(&deck_id);
        driver.dispatch(tune_cuts::open(deck_id, left));
    });
    use_drop(move || {
        if let Some(left) = model.peek().left() {
            LEFT.write().insert(deck_id, left);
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
    let eye = use_details_eye(show_details);
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let mut printing_open = use_signal(|| false);
    let mut hint_open = use_signal(|| false);
    let mut reason_open = use_signal(|| false);
    let drafts = use_signal(Drafts::default);
    let mut entering = driver.pile.entering;
    let control = use_swipe_control();
    use_offer_shortcuts(ShortcutsScreen::Swipe(CUTS_LABELS));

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
    let on_swipe = move |(swipe, card): (Swipe, Card)| {
        usage.peek().record_swipe(swipe.into());
        let action = match swipe {
            Swipe::Left | Swipe::Up => Action::Keep,
            Swipe::Right => {
                usage
                    .peek()
                    .record_removal(deck_id, card.scryfall_data.oracle_id);
                Action::Cut
            }
            Swipe::Down => Action::Undo,
        };
        driver.dispatch(action);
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
    let loading = state.pile_state().status() == remove_cards::Status::Loading;
    let can_undo = state.can_undo();
    let status_line = state.status_line();
    let count = state.count().map(|(at, of)| format!("{at}/{of}"));
    let cut_rows = state.cut_rows();
    let open_slots = state.open_slots().map(tune_cuts::open_slots);
    let currency = (state.pile_state().profile())
        .and_then(|profile| profile.price_target_currency)
        .unwrap_or_default();
    // The charts a reason points at read the deck as the swipes have left it, and stay drawn
    // while the modal runs back into the bubble.
    let charts = state.current().is_some().then(|| {
        let pile = state.pile_state();
        let metrics =
            DeckMetrics::from_entries_and_command_zone(pile.entries(), pile.command_zone());
        let bars = pile
            .profile()
            .map(|profile| targets::target_bars(profile, Some(&metrics)));
        (metrics, bars)
    });
    let rating = state.rating();
    drop(state);
    let fill = deck_drawer.read().as_ref().and_then(|d| d.fill);
    if (driver.pile.missing)() {
        return rsx! {
            DeckMissing {}
        };
    }
    let cut = match &view {
        View::Card(cut) => Some(cut.as_ref().clone()),
        View::Waiting
        | View::DeckFailed
        | View::Failed
        | View::Down
        | View::Stopped(_)
        | View::NoCuts
        | View::End { .. } => None,
    };
    let card_shown = current.is_some() && cut.is_some();

    rsx! {
        ScreenFrame {
            title: tune_cuts::TITLE,
            title_count: count.clone(),
            // Beside the deck's column the column holds the title's place, as on Remove.
            titled: deck_column && view != View::DeckFailed,
            on_hint: move |()| hint_open.set(true),
            if view == View::DeckFailed {
                div { class: "screen-content",
                    ScreenLoadFailed { message: deck_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                }
            } else {
                SwipeScreenBody {
                    // The run's status line in a row that keeps its height, then the reason.
                    top: rsx! {
                        div { class: "cuts-top",
                            p { class: "cuts-status", "aria-live": "polite",
                                if let Some(line) = status_line {
                                    "{line}"
                                }
                            }
                            if let Some(cut) = cut.clone() {
                                ReasonBubble {
                                    id: "{cut.scryfall_data_id}",
                                    reason: cut.reason,
                                    onclick: move |()| {
                                        reason_open.set(true);
                                        driver.dispatch(Action::More);
                                    },
                                }
                            } else if view == View::Waiting {
                                ReasonGhost {}
                            }
                        }
                    },
                    card: rsx! {
                        match view {
                            View::Card(_) if card_shown => rsx! {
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
                            View::Card(_) | View::Waiting | View::DeckFailed => rsx! {
                                CardGhost {}
                            },
                            View::Failed => rsx! {
                                CutsStop {
                                    heading: tune_cuts::DID_NOT_FINISH,
                                    action: tune_cuts::RETRY,
                                    on_action: move |()| driver.dispatch(Action::Retry),
                                }
                            },
                            View::Down => rsx! {
                                CutsDown { on_done: back_to_deck }
                            },
                            View::Stopped(why) => rsx! {
                                CutsStopped { why, on_back: back_to_deck }
                            },
                            View::NoCuts => rsx! {
                                CutsNoCuts { on_done: back_to_deck }
                            },
                            View::End { cut } => rsx! {
                                CutsEnd {
                                    heading: tune_cuts::cut_count(cut),
                                    rows: cut_rows,
                                    slots: open_slots,
                                    currency,
                                    // Adds has no screen yet, so its button waits for one.
                                    on_adds: Kind::Adds.is_built().then(|| EventHandler::new(|()| {})),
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
                        buttons: CUTS_LABELS.buttons(),
                        right_tone: CUTS_LABELS.right_tone,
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
                card: card.clone(),
                open: printing_open,
                mode: PrintingsMode::View,
            }
            if let Some(cut) = cut {
                ReasonModal {
                    open: reason_open,
                    id: "{card.scryfall_data.id}",
                    title: card.scryfall_data.name,
                    reason: cut.reason,
                    rated: cut.rated,
                    rating,
                    drafts,
                    on_keep: move |()| control.press(Swipe::Left),
                    on_cut: move |()| control.press(Swipe::Right),
                    on_rate: move |sent| driver.dispatch(Action::Rate(sent)),
                    if let Some((metrics, bars)) = charts {
                        ReasonCharts { charts: cut.charts, metrics, targets: bars }
                    }
                }
            }
        }
        if !deck_column {
            DeckDrawerSheet { open: deck_open, drawer: deck_drawer }
        }
        ContentHintDialog { open: hint_open, content: tune_cuts::cuts_hint() }
    }
}
