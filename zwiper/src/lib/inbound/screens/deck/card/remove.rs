//! Remove deck cards: swipe through a deck's cards to trim it.
//!
//! What the screen knows and does is `zwipe_ui::screens::remove_cards`; this
//! file draws its state, performs its effects and keeps the gestures, the
//! card's entrance and the sheets.

use std::collections::HashMap;

use components::icons::{self, EyeIcon};
use components::swipe_stack::{SwipeDock, use_swipe_control};
use components::{
    DeckDrawerSheet, DeckOpener, DockAction, DockButtonGhost, DockFilter, FromRow, REMOVE_LABELS,
    RootModel, ScreenLoadFailed, use_back_online, use_mounted, use_toast,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::card_sort_key::CardSortKey;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::filter::draft::{self, SheetConfig};
use zwipe_ui::filter::picker::Sources;
use zwipe_ui::screens::deck_cards;
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::screens::remove_cards::parked::RemoveParking;
use zwipe_ui::screens::remove_cards::{self, Action, BoardFilter, Effect, State, Status};

use super::components::card_info::{CardDetailsSheet, CardSkeleton};
use super::components::filter_store::{FilterScope, FilterStore};
use super::components::printing_sheet::PrintingSheet;
use super::pile::{Chrome, Pile};
use crate::inbound::components::auth::authed::use_authed;
use crate::inbound::components::card_filter::CardFilterPanel;
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::interactions::swipe::config::SwipeConfig;
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::interactions::swipe::{SwipeDownArea, SwipeStack};
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::swipe_confirm::{self, Said};
use crate::inbound::components::swipe_screen::SwipeScreenBody;
use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen, screen};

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
    /// The pile's writes, undo log and deck fetch.
    pile: Pile<State>,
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
            if self.pile.mounted.get() || effect.outlives_screen() {
                self.perform(effect);
            }
        }
    }

    /// Reruns the filter, as the filter sheet does when it applies.
    fn bump_filter(self) {
        let mut counter = self.filter_reset_counter;
        let current = *counter.peek();
        counter.set(current.wrapping_add(1));
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        // A loaded deck's cards go to the filter sheet before the model, and the filter reruns
        // once the model has them.
        let answer = move |action: Action| {
            let loaded = if let Action::Loaded { deck, .. } = &action {
                let mut deck_cards_for_filter = self.deck_cards_for_filter;
                deck_cards_for_filter.set(deck.entries.iter().map(|e| e.card.clone()).collect());
                true
            } else {
                false
            };
            self.dispatch(action);
            if loaded {
                self.bump_filter();
            }
        };
        match self.pile.perform(effect, answer) {
            Some(Chrome::Hint(hint)) => {
                hint_dialog::open_and_record_hint(
                    hint.key(),
                    self.pile.session,
                    self.pile.client,
                    self.hint_open,
                );
            }
            Some(Chrome::Said(said)) => swipe_confirm::confirm(self.said, &said),
            None => {}
        }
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
        pile: Pile {
            root,
            state_of: |state| state,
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
            unsaid: |_| false,
            reads_again: true,
        },
        // Swipe vocabulary hint: auto-opens on this user's first visit, the
        // grayed "?" in the util bar reopens it on demand.
        hint_open: use_signal(|| false),
        deck_cards_for_filter,
        filter_reset_counter,
        said: components::use_kept("remove said", || None),
    };
    use_back_online(Callback::new(move |()| driver.dispatch(Action::Online)));
    // Each deck card's image shines as its copy is.
    components::use_pile_finishes(move || components::copy_finishes(root.model.read().entries()));
    let mut swipe_hint_open = driver.hint_open;
    let usage_buffer = driver.pile.usage_buffer;
    let mut entering = driver.pile.entering;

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
