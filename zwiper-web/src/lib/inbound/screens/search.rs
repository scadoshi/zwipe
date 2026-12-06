//! The card search's results page at `/search?q=<text>`, signed in or out, over the
//! [`card_results`] model: every card the lookup matches for the text, in the card page's
//! several-cards grid, each opening its card page, and a ghost of the grid while they load. A
//! text only one card matches opens that card's page in this page's place.
//!
//! On a keyboard the results are a card grid ([`CardGridKeys`]): the cursor walks them, Enter opens the
//! cursor's card, the card keys act on it and `/` puts the cursor in the card search. Shift+H
//! lists them.

use components::hint::ContentHintDialog;
use components::list_end::{ListEnd, NextPageOnEnd};
use components::results_place::{self, KeptPlace, use_results_scroll, use_submits};
use components::{CardResultsGrid, CardResultsGridGhost, LoadFailed, focus_card_search};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_ui::hint::search_results as hint_copy;
use zwipe_ui::screens::card_results::{self, Action, Effect, State, Status};

use crate::inbound::cards::card_grid::{CardGridHost, CardGridKeys, use_card_grid};
use crate::inbound::cards::card_search::{lookup_cards, route_of};
use crate::inbound::cards::send_to::{SendToHost, use_send_to};
use crate::inbound::chrome::shortcuts::{CardPageKey, ShortcutsScreen, card_page_key};
use crate::inbound::shell::ScreenFrame;

/// The page's model with the handles that perform its effects. Copy, so every handler and task
/// holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    navigator: Navigator,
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
        }
    }
}

/// `/search?q=<text>`.
#[component]
pub fn Search(q: String) -> Element {
    let driver = Driver {
        model: use_signal(State::new),
        session: use_context(),
        client: use_context(),
        navigator: use_navigator(),
    };
    let dispatch = move |action: Action| driver.dispatch(action);
    let session = driver.session;
    let signed_in = move || session.read().as_ref().is_some_and(|s| !s.is_expired());
    let send_to = use_send_to();
    let grid = use_card_grid(
        use_memo(move || driver.model.read().cards().to_vec()),
        send_to,
    );
    let mut hint_open = use_signal(|| false);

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
    drop(state);

    let body = match status {
        Status::Several => rsx! {
            div { class: "screen-content content-enter web-card-list",
                CardGridKeys {
                    grid,
                    screen: ShortcutsScreen::SearchResults,
                    on_page_key: move |key: String| {
                        if card_page_key(&key) == Some(CardPageKey::Search) {
                            focus_card_search();
                        }
                    },
                }
                // The list's end, scrolled to or reached with End, loads the next page.
                NextPageOnEnd { on_end: move |()| dispatch(Action::LoadMore) }
                CardResultsGrid {
                    title,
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
    };

    rsx! {
        ScreenFrame {
            title: card_results::SCREEN_TITLE.to_owned(),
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

#[cfg(test)]
mod tests {
    /// The page's source, for its grid.
    const SOURCE: &str = include_str!("search.rs");

    #[test]
    fn the_results_are_the_shared_card_grid() {
        assert!(SOURCE.contains("screen: ShortcutsScreen::SearchResults,"));
        assert!(SOURCE.contains("CardGridHost { grid }"));
        assert!(
            SOURCE.contains("focus_card_search();"),
            "/ puts the cursor in the card search"
        );
    }
}
