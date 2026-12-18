//! A browse pile's swipe mode in the app, which a set's page and the card search results both open from a card in their grid: the pile in the swipe stack, a left swipe to the next card and a down swipe back one, and the dock's Send to and the details eye. The screen's model holds the pile; this draws it and hands every move back.

use components::icons::{DockIcon, EyeIcon, SEND};
use components::swipe_stack::{Swipe, SwipeDock, use_swipe_control};
use components::{DockButtonGhost, SEND_TO_ACTION, SendTo, SwipePile};
use dioxus::prelude::*;
use zwipe_core::domain::card::Card;
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::stack::browse::{self, Pile};

use crate::inbound::components::interactions::swipe::SwipeStack;
use crate::inbound::components::interactions::swipe::config::SwipeConfig;
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::swipe_screen::SwipeScreenBody;
use crate::inbound::components::telemetry::vocabulary::screen;
use crate::inbound::screens::deck::card::components::card_info::{CardDetailsSheet, CardSkeleton};
use crate::inbound::screens::deck::card::components::printing_sheet::PrintingSheet;

/// Pixels a swipe travels to commit.
const SWIPE_DISTANCE_PX: f64 = 90.0;
/// Pixels per millisecond a flick needs to commit.
const SWIPE_SPEED_PX_PER_MS: f64 = 2.5;

/// What a browse pile shows: the model's answers, read once a render.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowseView {
    /// What the pile shows.
    pub pile: Pile,
    /// The cards the swipe stack draws, the one on screen first.
    pub window: Vec<Card>,
    /// The line when the pile has no card at all.
    pub message: &'static str,
    /// The line when the next page failed, beside Retry.
    pub failed: &'static str,
}

impl BrowseView {
    /// The card on screen.
    fn current(&self) -> Option<Card> {
        self.window
            .first()
            .cloned()
            .filter(|_| self.pile == Pile::Showing)
    }
}

/// The page's swipe mode over `view`. `entering` is the top card's entrance after a step back. A left swipe calls `on_next`, a down swipe `on_back_one`, Send to `on_send_to` and Retry `on_retry`.
#[component]
pub fn BrowseSwipe(
    view: BrowseView,
    entering: Signal<Option<Direction>>,
    on_next: EventHandler<()>,
    on_back_one: EventHandler<()>,
    on_send_to: EventHandler<()>,
    on_retry: EventHandler<()>,
) -> Element {
    let show_details = use_signal(|| false);
    let mut printing_open = use_signal(|| false);
    let lift_top = use_signal(|| false);
    let control = use_swipe_control();
    let current = view.current();
    let no_card = current.is_none();
    // Signed out there are no decks to send to, so the dock leaves Send to out.
    let send_offered = try_use_context::<SendTo>().is_some_and(SendTo::offered);
    // While a page is out with no card to show, the dock is a ghost too.
    let ghost = view.pile == Pile::Loading;
    let swipe_config = SwipeConfig::new(
        vec![Direction::Left, Direction::Down],
        SWIPE_DISTANCE_PX,
        SWIPE_SPEED_PX_PER_MS,
    );
    rsx! {
        SwipeScreenBody {
            // A browse pile has no sources and says nothing after a swipe; its top row keeps the
            // line anyway, so the card stands where every swipe screen's does.
            top: rsx! {
                components::LastRow { said: None }
            },
            card: rsx! {
                SwipePile {
                    pile: view.pile,
                    message: view.message,
                    failed: view.failed,
                    on_back_one: move |()| on_back_one.call(()),
                    on_retry: move |()| on_retry.call(()),
                    loading: rsx! { CardSkeleton {} },
                    end: rsx! { CardSkeleton { note: browse::END.to_owned() } },
                    stack: rsx! {
                        SwipeStack {
                            control: Some(control),
                            lift: Some(lift_top),
                            cards: view.window,
                            config: swipe_config,
                            entering,
                            on_swipe_left: move |_card: Card| on_next.call(()),
                            on_swipe_right: move |_card: Card| {},
                            on_swipe_up: move |_card: Card| {},
                            on_swipe_down: move |_card: Card| on_back_one.call(()),
                        }
                    },
                }
            },
        }
        div { class: "swipe-bottom-row",
            SwipeDock {
                control,
                buttons: vec![(Swipe::Left, browse::NEXT), (Swipe::Down, browse::BACK_ONE)],
                card_on_top: !no_card,
                labeled: false,
                ghost,
                on_undo: move |()| on_back_one.call(()),
                div { class: "action-dock",
                    if ghost {
                        DockButtonGhost {}
                        DockButtonGhost {}
                    } else {
                        if send_offered {
                            button {
                                class: "action-dock-btn",
                                "aria-label": zwipe_ui::send_to::TITLE,
                                "data-action": SEND_TO_ACTION,
                                disabled: no_card,
                                onclick: move |_| on_send_to.call(()),
                                DockIcon { path: SEND }
                            }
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
                }
            }
        }
        if let Some(card) = current {
            CardDetailsSheet {
                on_image: move |()| {
                    let mut lift = lift_top;
                    lift.set(true);
                },
                open: show_details,
                card: card.clone(),
                on_printings: move |()| printing_open.set(true),
            }
            PrintingSheet { host_screen: screen::CARD, card, open: printing_open, mode: PrintingsMode::View }
        }
    }
}
