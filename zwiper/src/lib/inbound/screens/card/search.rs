//! The card search's results page in the app at `/search?q=<text>`, over the shared
//! [`card_results`] model: every card the lookup matches for the text, in the card page's
//! results grid, and a ghost of the grid while they load. A text only one card matches opens
//! that card's page in this page's place. A card tapped opens swipe mode (`&swipe=1`) on it to go
//! through the results one card at a time, as a set's page does ([`BrowseSwipe`]); Back returns
//! to the grid.

use components::hint::ContentHintDialog;
use components::list_end::{ListEnd, NextPageOnEnd};
use components::results_place::{self, KeptPlace, use_grid_place, use_submits};
use components::{
    CardResultsGrid, CardResultsGridGhost, LoadFailed, ScreenLoadFailed, SendTo, Toasts, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_ui::hint::one_time::DeckLayout;
use zwipe_ui::hint::{browse_swipe, search_results as hint_copy};
use zwipe_ui::screens::card_results::{self, Action, Effect, State, Status};

use crate::inbound::components::browse_swipe::{BrowseSwipe, BrowseView};
use crate::inbound::components::card_search::{lookup_cards, route_of};
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::navigation::return_to;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;

/// The page's model with the handles that perform its effects. Copy, so every handler and task
/// holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    navigator: Navigator,
    toasts: Toasts,
    send_to: SendTo,
    /// The top card's entrance after a step back.
    entering: Signal<Option<Direction>>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Whether a live session is held.
    fn signed_in(self) -> bool {
        self.session
            .peek()
            .as_ref()
            .is_some_and(|s| !s.is_expired())
    }

    /// Swipe mode's route for the text on screen.
    fn swipe_route(self) -> Router {
        Router::Search {
            q: self.model.peek().query().to_owned(),
            swipe: Some("1".to_owned()),
        }
    }

    /// Performs one of the model's effects.
    fn perform(self, effect: Effect) {
        match effect {
            Effect::Lookup { ticket, lookup } => {
                spawn(async move {
                    let reply = match lookup_cards(self.session, self.client, &lookup).await {
                        Ok(cards) => Action::Loaded { ticket, cards },
                        Err(failure) => Action::Failed { ticket, failure },
                    };
                    self.dispatch(reply);
                });
            }
            Effect::Replace(to) => {
                if let Some(route) = route_of(to) {
                    self.navigator.replace(route);
                }
            }
            Effect::Navigate(to) => {
                if let Some(route) = route_of(to) {
                    self.navigator.push(route);
                }
            }
            Effect::OpenSwipe => {
                self.navigator.push(self.swipe_route());
            }
            Effect::LogIn => {
                // Sign-in comes back to the card on screen.
                return_to::remember(self.swipe_route());
                self.navigator.push(Router::Login {});
            }
            Effect::OpenSendTo(card) => self.send_to.open_with(*card, false),
            Effect::Enter(side) => {
                let mut entering = self.entering;
                entering.set(Some(Direction::from(side)));
            }
            Effect::Toast(toast) => ui_toast::raise(self.toasts, toast),
        }
    }
}

/// `/search?q=<text>`, with `&swipe=1` for swipe mode.
#[component]
pub fn Search(q: String, swipe: Option<String>) -> Element {
    let navigator = use_navigator();
    let driver = Driver {
        model: use_signal(State::new),
        session: use_context(),
        client: use_context(),
        navigator,
        toasts: use_toast(),
        send_to: use_context(),
        entering: use_signal(|| None),
    };
    let swiping = swipe.is_some();
    let dispatch = move |action: Action| driver.dispatch(action);

    // Back from a card finds the results it kept, every page loaded, scrolled where they were
    // and swipe mode on the card it was on; anything else looks the text up.
    let scroll = use_signal(|| 0.0_f64);
    use_grid_place(scroll, swiping);
    use_effect(use_reactive!(|q| {
        let signed_in = driver
            .session
            .peek()
            .as_ref()
            .is_some_and(|s| !s.is_expired());
        if let Some(place) = results_place::kept_for(&q, signed_in) {
            let on_screen = place.kept.on_screen();
            dispatch(Action::Resume(place.kept));
            if swiping && let Some(id) = on_screen {
                dispatch(Action::ResumeSwipe(id));
            }
            results_place::return_to(scroll, place.scroll);
        } else {
            results_place::fresh_start();
            dispatch(Action::Load(q));
        }
    }));
    // A submit of the text already on screen changes no route: it loads page 1 again, at the top.
    use_submits(Callback::new(move |text: String| {
        if text == driver.model.peek().query() {
            results_place::fresh_start();
            dispatch(Action::Load(text));
        }
    }));
    use_drop(move || {
        if let Some(kept) = driver.model.peek().kept() {
            results_place::keep(KeptPlace {
                kept,
                scroll: *scroll.peek(),
                signed_in: driver
                    .session
                    .peek()
                    .as_ref()
                    .is_some_and(|s| !s.is_expired()),
            });
        }
    });

    // The results' `?`, after their title in the header.
    let mut hint_open = use_signal(|| false);

    let state = driver.model.read();
    let status = state.status();
    let cards = state.cards().to_vec();
    let summary = state.summary();
    let title = state.title();
    let has_more = state.has_more();
    let page_failed = state.page_failed();
    let dealt_from = state.dealt_from();
    let view = BrowseView {
        pile: state.pile(),
        window: state.window().to_vec(),
        message: state.message().unwrap_or(card_results::NO_MATCH),
        failed: state.pile_failed(),
    };
    drop(state);

    let body = if swiping {
        rsx! {
            BrowseSwipe {
                view,
                entering: driver.entering,
                on_next: move |()| dispatch(Action::Next),
                on_back_one: move |()| dispatch(Action::BackOne),
                on_send_to: move |()| dispatch(Action::SendTo { signed_in: driver.signed_in() }),
                on_retry: move |()| dispatch(Action::Retry),
            }
        }
    } else {
        match status {
            Status::Several => rsx! {
                div { class: "screen-content content-enter card-page-list",
                    NextPageOnEnd { on_end: move |()| dispatch(Action::LoadMore) }
                    CardResultsGrid {
                        title: None,
                        summary,
                        cards,
                        on_select: move |id: Uuid| dispatch(Action::Pick(id)),
                        dealt_from,
                    }
                    // Scrolling to it loads the next page.
                    if page_failed {
                        LoadFailed {
                            message: card_results::MORE_FAILED,
                            on_retry: move |()| dispatch(Action::Retry),
                        }
                    } else if has_more {
                        ListEnd {}
                    }
                }
            },
            Status::Loading => rsx! {
                div { class: "screen-content card-page-list",
                    CardResultsGridGhost { summary: true }
                }
            },
            Status::NoQuery => rsx! {
                div { class: "screen-content",
                    div { class: "message-empty",
                        span { class: "chip-note", {card_results::NO_QUERY} }
                    }
                }
            },
            Status::NoMatch => rsx! {
                div { class: "screen-content card-page-list",
                    p { class: "card-page-message",
                        span { class: "chip-note", {card_results::NO_MATCH} }
                    }
                }
            },
            Status::RateLimited | Status::Failed => {
                let message = if status == Status::RateLimited {
                    card_results::RATE_LIMITED
                } else {
                    card_results::FAILED
                };
                rsx! {
                    div { class: "screen-content",
                        ScreenLoadFailed { message, on_retry: move |()| dispatch(Action::Retry) }
                    }
                }
            }
        }
    };

    // Swiping, the hint names the swipe mode's own moves and dock keys instead of the page's.
    let hint = if swiping {
        browse_swipe::content(
            hint_copy::TITLE,
            DeckLayout::Narrow,
            driver.send_to.offered(),
        )
    } else {
        hint_copy::content()
    };

    rsx! {
        div { class: "screen",
            ScreenHeader {
                back: move |()| navigator.go_back(),
                title: title.to_owned(),
                on_hint: move |()| hint_open.set(true),
            }
            {body}
        }
        ContentHintDialog { open: hint_open, content: hint }
    }
}
