//! Cuts: swipe through the few cards a Tune run says the deck would miss least.
//!
//! What the screen knows and does is `zwipe_ui::screens::tune_cuts`; this file draws its state
//! and performs its effects. Its cards are a Remove pile dealt only the run's cuts, so a cut is
//! Remove's own remove and every pile effect runs through the `Pile` Remove uses. Right cuts,
//! left keeps and down undoes, by drag or the three buttons under the card. The reason sits in
//! a box over the card with the thumbs that rate it, and the box grows to show a reason cut
//! short and the charts the reason points at.

use std::collections::HashMap;
use std::time::Duration;

use components::hint::ContentHintDialog;
use components::icons::EyeIcon;
use components::swipe_stack::{SwipeDock, use_swipe_control};
use components::tune::{
    CutsDown, CutsEnd, CutsNoCuts, CutsStop, CutsStopped, RUN_STEPS, ReasonBox, ReasonCharts,
    ReasonGhost,
};
use components::{
    CUTS_LABELS, DeckDrawerSheet, DeckOpener, DockButtonGhost, OverlayBackStack, RootModel,
    ScreenLoadFailed, use_back_online, use_mounted, use_toast,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_client::ClientError;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::http::contracts::tune::{HttpTuneRating, TuneAction};
use zwipe_ui::deck::targets;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::screens::tune_cuts::feedback::Drafts;
use zwipe_ui::screens::tune_cuts::{self, Action, Effect, Kind, Left, State, View};
use zwipe_ui::screens::{deck_cards, remove_cards};

use super::components::card_info::{CardDetailsSheet, CardSkeleton};
use super::components::printing_sheet::PrintingSheet;
use super::pile::Pile;
use crate::inbound::components::auth::authed::use_authed;
use crate::inbound::components::interactions::swipe::config::SwipeConfig;
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::interactions::swipe::{SwipeDownArea, SwipeStack};
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::swipe_screen::SwipeScreenBody;
use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen, screen};
use crate::inbound::router::Router;
use crate::outbound::timer;

/// Pixels a swipe travels to commit.
const SWIPE_DISTANCE_PX: f64 = 90.0;
/// Pixels per millisecond a flick needs to commit.
const SWIPE_SPEED_PX_PER_MS: f64 = 2.5;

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
        let (writes, effects) = {
            let mut model = model.write();
            let effects = model.update(action);
            (model.take_copy_writes(), effects)
        };
        for write in writes {
            if self.pile.mounted.get() || write.outlives_screen() {
                let answer = move |action| self.dispatch(Action::Pile(Box::new(action)));
                self.pile.set_copies(write, answer);
            }
        }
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
                    answered: !matches!(e, ClientError::Network(_)),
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
    let navigator = use_navigator();
    let root = RootModel::use_new(State::new);
    let driver = Driver {
        root,
        pile: Pile {
            root,
            state_of: State::pile_state,
            mounted: use_mounted(),
            navigator,
            toast: use_toast(),
            // Cuts runs Remove's pile, so its requests report under Remove's screen.
            authed: use_authed(Screen::Deck(DeckScreen::CardRemove)),
            session: use_context(),
            client: use_context(),
            usage_buffer: use_context(),
            undo_store: use_context(),
            entering: use_signal(|| None),
            // A cut refused because the card already left the deck moves on to the next cut,
            // which is what the player asked for.
            unsaid: ClientError::is_deck_card_gone,
            reads_again: false,
        },
    };
    use_back_online(Callback::new(move |()| {
        driver.dispatch(Action::Pile(Box::new(remove_cards::Action::Online)));
    }));
    let model = root.model;
    // Each deck card's image shines as its copy is.
    components::use_pile_finishes(move || {
        components::copy_finishes(model.read().pile_state().entries())
    });
    let usage_buffer = driver.pile.usage_buffer;
    let entering = driver.pile.entering;
    // Opens on what this deck's Cuts left behind, if anything; leaving parks it again.
    use_hook(move || {
        let left = LEFT.write().remove(&deck_id);
        driver.dispatch(tune_cuts::open(deck_id, left));
    });
    use_drop(move || {
        if let Ok(state) = model.try_peek()
            && let Some(left) = state.left()
        {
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
    let loading = state.pile_state().status() == remove_cards::Status::Loading;
    let can_undo = state.can_undo();
    let status_line = state.status_line();
    let count = state.count().map(|(at, of)| format!("{at}/{of}"));
    let cut_rows = state.cut_rows();
    let open_slots = state.open_slots().map(tune_cuts::open_slots);
    let currency = (state.pile_state().profile())
        .and_then(|profile| profile.price_target_currency)
        .unwrap_or_default();
    // The charts a reason points at read the deck as the swipes have left it.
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
    let card_name = current
        .as_ref()
        .map_or_else(String::new, |card| card.scryfall_data.name.clone());
    // What stands in the card's place when no card does.
    let stand_in = match view.clone() {
        View::Card(_) | View::Waiting | View::DeckFailed => rsx! {
            CardSkeleton {}
        },
        View::Failed => rsx! {
            CutsStop {
                heading: tune_cuts::DID_NOT_FINISH,
                action: tune_cuts::RETRY,
                on_action: move |()| driver.dispatch(Action::Retry),
            }
        },
        View::Down => rsx! {
            CutsDown { on_done: back }
        },
        View::Stopped(why) => rsx! {
            CutsStopped { why, on_back: back }
        },
        View::NoCuts => rsx! {
            CutsNoCuts { on_done: back }
        },
        View::End { cut } => rsx! {
            CutsEnd {
                heading: tune_cuts::cut_count(cut),
                rows: cut_rows,
                slots: open_slots,
                currency,
                on_adds: Kind::Adds.is_built().then(|| EventHandler::new(move |()| {
                    navigator.replace(Router::TuneAdds { deck_id });
                })),
                on_done: back,
            }
        },
    };

    rsx! {
        div { class: "screen",
            ScreenHeader {
                back: header_back,
                title: tune_cuts::TITLE,
                title_count: count,
                on_hint: move |()| hint_open.set(true),
            }

            if view == View::DeckFailed {
                div { class: "screen-content",
                    ScreenLoadFailed { message: deck_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                }
            } else {
                SwipeScreenBody {
                    // The reason, or the box that holds its place and says what the run is doing.
                    top: rsx! {
                        div { class: "cuts-top",
                            if let Some(cut) = cut {
                                ReasonBox {
                                    id: "{cut.scryfall_data_id}",
                                    name: card_name,
                                    reason: cut.reason,
                                    rated: cut.rated,
                                    given: cut.verdict,
                                    rating,
                                    drafts,
                                    charted: charts.is_some() && !cut.charts.is_empty(),
                                    on_more: move |()| driver.dispatch(Action::More),
                                    on_rate: move |sent| driver.dispatch(Action::Rate(sent)),
                                    if let Some((metrics, bars)) = charts {
                                        ReasonCharts { charts: cut.charts, metrics, targets: bars }
                                    }
                                }
                            } else if view == View::Waiting {
                                ReasonGhost { status: status_line }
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
                                    driver.dispatch(Action::Keep);
                                },
                                on_swipe_right: move |card: Card| {
                                    usage_buffer().record_swipe(Direction::Right);
                                    usage_buffer().record_removal(deck_id, card.scryfall_data.oracle_id);
                                    driver.dispatch(Action::Cut);
                                },
                                // Up isn't among the swipes Cuts allows.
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
                        buttons: CUTS_LABELS.buttons(),
                        right_tone: CUTS_LABELS.right_tone,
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
                    host_screen: screen::DECK_CARD_REMOVE,
                    mode: PrintingsMode::View,
                    card,
                    open: printing_open,
                }
            }

            DeckDrawerSheet { open: deck_open, drawer: deck_drawer }
            ContentHintDialog { open: hint_open, content: tune_cuts::cuts_hint() }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_headers_back_shuts_an_open_box_before_it_leaves() {
        let source = include_str!("cuts.rs");
        let (screen, _) = source.split_once("#[cfg(test)]").unwrap();
        assert!(screen.contains("back: header_back,"));
        assert!(
            screen.contains("if !overlays.close_top() {\n            navigator.go_back();"),
            "the page is left only with nothing open over it"
        );
    }
}
