//! The card search's results page at `/search?q=<text>`, signed in or out, over the
//! [`card_results`] model: every card the lookup matches for the text, in the card page's
//! several-cards grid, and a ghost of the grid while they load. A text only one card matches
//! opens that card's page in this page's place.
//!
//! A card tapped, or Enter on the cursor's, opens swipe mode on it (`&swipe=<card id>`, the
//! address following the card on screen) to go through the results one card at a time, as a
//! set's page does ([`BrowseSwipe`]); Back, the header's too, finds the grid with the cursor on
//! the last card seen, from a shared swipe link or a reload as well.
//!
//! On a keyboard the results are a card grid ([`CardGridKeys`]): the cursor walks them, Enter opens the
//! cursor's card in swipe mode, the card keys act on it and `/` puts the cursor in the card search.
//! Shift+H lists them.

use components::hint::ContentHintDialog;
use components::list_end::{ListEnd, NextPageOnEnd};
use components::results_place::{self, KeptPlace, use_results_scroll, use_submits};
use components::{
    CardResultsGrid, CardResultsGridGhost, LoadFailed, focus_card_search, use_title_in_header,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_ui::hint::search_results as hint_copy;
use zwipe_ui::screens::card_results::{self, Action, Effect, State, Status};
use zwipe_ui::stack;

use crate::inbound::cards::browse_swipe::{BrowseSwipe, BrowseView};
use crate::inbound::cards::card_grid::{CardGridHost, CardGridKeys, use_card_grid};
use crate::inbound::cards::card_search::{lookup_cards, route_of};
use crate::inbound::cards::send_to::{SendToHost, use_send_to};
use crate::inbound::chrome::shortcuts::{CardPageKey, ShortcutsScreen, card_page_key};
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::session::return_to;
use crate::inbound::shell::ScreenFrame;

/// The page's model with the handles that perform its effects. Copy, so every handler and task
/// holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    navigator: Navigator,
    toasts: Toasts,
    send_to: components::SendTo,
    /// The top card's entrance after a step back, until the stack says it has come in.
    entering: Signal<Option<stack::Direction>>,
    /// Whether this screen's grid pushed swipe mode, so the entry before it is the grid.
    from_grid: Signal<bool>,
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

    /// Swipe mode's address, naming the card on screen so a reload or a link resumes on it.
    fn swipe_route(self) -> Route {
        let model = self.model.peek();
        Route::Search {
            q: model.query().to_owned(),
            swipe: Some(
                model
                    .current()
                    .map_or_else(|| "1".to_owned(), |card| card.scryfall_data.id.to_string()),
            ),
        }
    }

    /// The header's Back in swipe mode: the grid, its cursor on the card on screen. Back through
    /// history when the grid pushed swipe mode, so no entry repeats; else (a shared link, a
    /// reload) the grid takes swipe mode's place.
    fn back_to_grid(self) {
        let mut from_grid = self.from_grid;
        if *from_grid.peek() && self.navigator.can_go_back() {
            from_grid.set(false);
            self.navigator.go_back();
            return;
        }
        self.navigator.replace(Route::Search {
            q: self.model.peek().query().to_owned(),
            swipe: None,
        });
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
                let mut from_grid = self.from_grid;
                from_grid.set(true);
                self.navigator.push(self.swipe_route());
            }
            Effect::LogIn => {
                // Sign-in comes back to the card on screen.
                return_to::remember(&self.swipe_route());
                self.navigator.push(Route::Login {});
            }
            Effect::OpenSendTo(card) => self.send_to.open_with(*card, false),
            Effect::Enter(side) => {
                let mut entering = self.entering;
                entering.set(Some(side));
            }
            Effect::Toast(t) => toast::raise(self.toasts, &t),
        }
    }
}

/// Scrolls the page's box back to its top.
const TO_TOP_JS: &str =
    "document.querySelectorAll('.web-scroll-screen').forEach((e) => { e.scrollTop = 0; });";

/// `/search?q=<text>`, with `&swipe=<card id>` for swipe mode on that card (any other value:
/// where the pile is).
#[component]
pub fn Search(q: String, swipe: Option<String>) -> Element {
    let send_to = use_send_to();
    let driver = Driver {
        model: use_signal(State::new),
        session: use_context(),
        client: use_context(),
        navigator: use_navigator(),
        toasts: use_toast(),
        send_to,
        entering: use_signal(|| None),
        from_grid: use_signal(|| false),
    };
    let swiping = swipe.is_some();
    let dispatch = move |action: Action| driver.dispatch(action);
    let session = driver.session;
    let signed_in = move || session.read().as_ref().is_some_and(|s| !s.is_expired());
    let grid = use_card_grid(
        use_memo(move || driver.model.read().cards().to_vec()),
        send_to,
    );
    let mut hint_open = use_signal(|| false);
    let in_header = use_title_in_header();

    // Back from a card finds the results it kept, every page loaded, scrolled where they were;
    // anything else looks the text up.
    let mut scroll = use_signal(|| 0.0_f64);
    use_results_scroll(Callback::new(move |y: f64| scroll.set(y)));
    use_effect(use_reactive!(|q| {
        let signed_in = driver
            .session
            .peek()
            .as_ref()
            .is_some_and(|s| !s.is_expired());
        if let Some(place) = results_place::kept_for(&q, signed_in) {
            dispatch(Action::Resume(place.kept));
            results_place::restore_place(place.scroll);
        } else {
            results_place::fresh_start();
            dispatch(Action::Load(q));
        }
    }));
    // A reload or a link in swipe mode resumes on the address's card.
    use_effect(use_reactive!(|swipe| {
        if let Some(id) = swipe.as_deref().and_then(|s| Uuid::parse_str(s).ok()) {
            dispatch(Action::ResumeSwipe(id));
        }
    }));
    // The address follows the card on screen, in place, so reload and back-forward come back to it.
    use_effect(use_reactive!(|swipe| {
        let model = driver.model.read();
        let Some(card) = model
            .current()
            .filter(|_| swipe.is_some() && !model.resuming())
        else {
            return;
        };
        let id = card.scryfall_data.id.to_string();
        if swipe.as_deref() != Some(id.as_str()) {
            drop(model);
            driver.navigator.replace(driver.swipe_route());
        }
    }));
    // Swipe mode opens at the page's top, wherever the grid was scrolled to its card.
    use_effect(use_reactive!(|swiping| {
        if swiping {
            document::eval(TO_TOP_JS);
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

    let state = driver.model.read();
    let status = state.status();
    let cards = state.cards().to_vec();
    let title = state.title();
    let has_more = state.has_more();
    let dealt_from = state.dealt_from();
    let seen = state.seen().map(|c| c.scryfall_data.id);
    let view = BrowseView {
        pile: state.pile(),
        window: state.window().to_vec(),
        can_back_one: state.can_back_one(),
        message: state.message().unwrap_or(card_results::NO_MATCH),
        failed: card_results::MORE_FAILED,
    };
    drop(state);
    let model = driver.model;
    let card_on_top = use_callback(move |()| model.peek().current().is_some());

    let body = if swiping {
        rsx! {
            BrowseSwipe {
                view,
                entering: driver.entering,
                card_on_top,
                on_next: move |()| dispatch(Action::Next),
                on_back_one: move |()| dispatch(Action::BackOne),
                on_send_to: move |()| dispatch(Action::SendTo { signed_in: driver.signed_in() }),
                on_retry: move |()| dispatch(Action::Retry),
            }
        }
    } else {
        match status {
            Status::Several => rsx! {
                div { class: "screen-content content-enter web-card-list",
                    CardGridKeys {
                        grid,
                        screen: ShortcutsScreen::SearchResults,
                        cursor_at: seen,
                        on_page_key: move |key: String| {
                            if card_page_key(&key) == Some(CardPageKey::Search) {
                                focus_card_search();
                            }
                        },
                    }
                    // The list's end, scrolled to or reached with End, loads the next page.
                    NextPageOnEnd { on_end: move |()| dispatch(Action::LoadMore) }
                    // The header names the results while it carries the title.
                    CardResultsGrid {
                        title: (!in_header).then(|| title.clone()),
                        cards,
                        faces: grid.faces(),
                        on_select: move |id: Uuid| dispatch(Action::Pick(id)),
                        dealt_from,
                    }
                    // Reaching it, by scroll or End, loads the next page.
                    if has_more {
                        ListEnd {}
                    }
                }
            },
            Status::Loading => rsx! {
                div { class: "screen-content web-card-list", CardResultsGridGhost {} }
            },
            Status::NoMatch => rsx! {
                div { class: "screen-content web-card-list",
                    p { class: "web-card-message",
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
                        LoadFailed { message, on_retry: move |()| dispatch(Action::Retry) }
                    }
                }
            }
        }
    };

    rsx! {
        ScreenFrame {
            title: screen_title(swiping, status, title),
            titled: draws_own_title(swiping, status),
            on_back: swiping.then(|| Callback::new(move |()| driver.back_to_grid())),
            on_hint: move |()| hint_open.set(true),
            {body}
        }
        CardGridHost { grid }
        ContentHintDialog { open: hint_open, content: hint_copy::content() }
        if signed_in() {
            SendToHost { send_to }
        }
    }
}

/// Whether the screen draws its own h1: only the grid of several cards titles itself, and only
/// while it is not swiping. Every other state takes the frame's title.
fn draws_own_title(swiping: bool, status: Status) -> bool {
    !swiping && status == Status::Several
}

/// The screen's title: the grid of several cards is named by its query (`title`), which the
/// header carries where the grid's own heading gives way to it; every other state is the
/// screen's.
fn screen_title(swiping: bool, status: Status, title: String) -> String {
    if draws_own_title(swiping, status) {
        title
    } else {
        card_results::SCREEN_TITLE.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_results_grid_is_named_by_its_query_and_every_other_state_by_the_screen() {
        let query = "Cards matching \u{201c}sol\u{201d}".to_owned();
        assert_eq!(
            screen_title(/* swiping */ false, Status::Several, query.clone()),
            query
        );
        assert_eq!(
            screen_title(/* swiping */ true, Status::Several, query.clone()),
            card_results::SCREEN_TITLE
        );
        assert_eq!(
            screen_title(/* swiping */ false, Status::Loading, query),
            card_results::SCREEN_TITLE
        );
    }

    #[test]
    fn only_the_results_grid_titles_itself_and_every_other_state_takes_the_frame_s_title() {
        assert!(draws_own_title(/* swiping */ false, Status::Several));
        for status in [
            Status::Loading,
            Status::NoMatch,
            Status::RateLimited,
            Status::Failed,
        ] {
            assert!(
                !draws_own_title(false, status),
                "{status:?} has no h1 of its own"
            );
        }
        assert!(
            !draws_own_title(/* swiping */ true, Status::Several),
            "a swipe takes the frame's title"
        );
    }
}
