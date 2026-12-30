//! The Sets page and a set's page in the app, over the shared `set_list` and `set_cards` models.
//!
//! The Sets page lists every set newest first by year, from the app's catalog cache, and is open signed out. A set's page shows its cards in the card results grid in collector number order, with the dock's funnel opening the card filter; a card tapped opens swipe mode (`?swipe=1`) on it to go through the set one card at a time, Back returning to the grid, where the dock carries Send to and the details eye. A set's page is open signed out too, Send to asking for a login. Back to it finds its cards, filter and place as they were.

use components::hint::ContentHintDialog;
use components::results_place::{self, use_grid_place};
use components::{
    DockFilter, ScreenTitle, SendTo, SetCardsGrid, SetFacts, SetFactsGhost, SetList, SetTitleGhost,
    Toasts, use_kept, use_kept_scroll, use_set_page_chips, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::filter;
use zwipe_ui::filter::draft::{self, SheetConfig};
use zwipe_ui::hint::one_time::DeckLayout;
use zwipe_ui::hint::{browse_swipe, set_page as set_hint};
use zwipe_ui::screens::set_cards::{self, Destination};
use zwipe_ui::screens::set_list::{self, Catalog};

use crate::inbound::components::browse_swipe::{BrowseSwipe, BrowseView};
use crate::inbound::components::card_filter::CardFilterPanel;
use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::navigation::{back_handler, return_to};
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;

/// An anchor inside the box the Sets list scrolls in.
const LIST_SCROLLERS: [&str; 1] = [".set-list"];

/// `/sets`: every set, newest first by year.
#[component]
pub fn Sets() -> Element {
    let navigator = use_navigator();
    let cache: CatalogCache = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let model = use_kept("set-list model", set_list::State::new);
    let years_open = use_signal(|| false);
    let search = use_kept("set-list search", String::new);
    let mut hint_open = hint_dialog::use_one_time_hint(OneTimeHint::SetList.key());
    let dispatch = move |action: set_list::Action| {
        let mut model = model;
        let effects = model.write().update(action);
        for effect in effects {
            match effect {
                set_list::Effect::EnsureCatalog => cache.ensure_set_catalog(client),
                set_list::Effect::Navigate(set_list::Destination::Set(code)) => {
                    navigator.push(Router::SetCards { code, swipe: None });
                }
            }
        }
    };
    use_hook(move || dispatch(set_list::Action::Load));
    // Back from a set finds the list scrolled where it was.
    let listed = use_memo(move || matches!(Catalog::from(&*cache.0.read()), Catalog::Loaded(_)));
    use_kept_scroll("set-list scroll", &LIST_SCROLLERS, listed.into());

    let body = model
        .read()
        .body(Catalog::from(&*cache.0.read()), &search.read());
    rsx! {
        div { class: "screen",
            ScreenHeader {
                back: move |()| navigator.go_back(),
                title: set_list::TITLE,
                on_hint: move |()| hint_open.set(true),
            }
            OneTimeHintDialog { open: hint_open, hint: OneTimeHint::SetList }
            div { class: "screen-content content-enter",
                SetList { body, class: if listed() { "app-set-list rows-land" } else { "app-set-list" }, years_open, search, on_action: dispatch }
            }
        }
    }
}

/// The set page's model with the handles that perform its effects. Copy, so every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<set_cards::State>,
    cache: CatalogCache,
    client: Signal<ZwipeClient>,
    session: Signal<Option<Session>>,
    navigator: Navigator,
    toasts: Toasts,
    send_to: SendTo,
    entering: Signal<Option<Direction>>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: set_cards::Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Hands the model what the catalog says about its code, while it waits on it.
    fn resolve(self) {
        let found = self.model.peek().lookup(&self.cache.0.read());
        if let Some(action) = found {
            self.dispatch(action);
        }
    }

    /// Whether a live session is held.
    fn signed_in(self) -> bool {
        self.session
            .peek()
            .as_ref()
            .is_some_and(|s| !s.is_expired())
    }

    /// Performs one of the model's effects.
    fn perform(self, effect: set_cards::Effect) {
        match effect {
            set_cards::Effect::EnsureCatalog => {
                self.cache.ensure_set_catalog(self.client);
                self.resolve();
            }
            set_cards::Effect::SearchCards {
                ticket,
                code,
                query,
            } => {
                let client = self.client;
                spawn(async move {
                    let http = client.peek().clone();
                    let reply = http.search_set_cards(&code, &query).await;
                    self.dispatch(match reply {
                        Ok(cards) => set_cards::Action::Loaded { ticket, cards },
                        Err(_) => set_cards::Action::Failed { ticket },
                    });
                });
            }
            set_cards::Effect::Enter(side) => {
                let mut entering = self.entering;
                entering.set(Some(Direction::from(side)));
            }
            set_cards::Effect::OpenSendTo(card) => self.send_to.open_with(*card, false),
            set_cards::Effect::Navigate(to) => {
                self.navigator.push(match to {
                    Destination::Swipe => Router::SetCards {
                        code: self.model.peek().code().to_owned(),
                        swipe: Some("1".to_owned()),
                    },
                    Destination::Login => {
                        // Sign-in comes back to the card on screen.
                        return_to::remember(Router::SetCards {
                            code: self.model.peek().code().to_owned(),
                            swipe: Some("1".to_owned()),
                        });
                        Router::Login {}
                    }
                });
            }
            set_cards::Effect::Toast(toast) => ui_toast::raise(self.toasts, toast),
        }
    }
}

/// `/sets/<code>`, with `?swipe=1` for swipe mode.
#[component]
pub fn SetCards(code: String, swipe: Option<String>) -> Element {
    let navigator = use_navigator();
    let driver = Driver {
        model: use_kept("set-cards model", set_cards::State::new),
        cache: use_context(),
        client: use_context(),
        session: use_context(),
        navigator,
        toasts: use_toast(),
        send_to: use_context(),
        entering: use_signal(|| None),
    };
    let dispatch = move |action: set_cards::Action| driver.dispatch(action);
    let swiping = swipe.is_some();
    // A chip of this set on a card here goes back to the set's page, as the header's Back does.
    use_set_page_chips(
        swiping,
        use_callback(move |()| driver.model.peek().code().to_owned()),
        use_callback(move |()| {
            let code = driver.model.peek().code().to_owned();
            back_handler::back_or(navigator, Router::SetCards { code, swipe: None });
        }),
    );

    // Back to the page finds the cards it kept, scrolled where they were; another set starts fresh.
    let scroll = use_kept("set-cards scroll", || 0.0_f64);
    use_grid_place(scroll, swiping);
    // Once, before the code's own effect opens another set: a request out from there on is this page's.
    let mounted_on = code.clone();
    use_effect(move || {
        if driver.model.peek().code().eq_ignore_ascii_case(&mounted_on) {
            dispatch(set_cards::Action::Returned);
        }
    });
    use_effect(use_reactive!(|code| {
        if driver.model.peek().code().eq_ignore_ascii_case(&code) {
            results_place::restore_place(*scroll.peek());
        } else {
            results_place::fresh_start();
            dispatch(set_cards::Action::Open(code));
        }
    }));
    // The catalog settling hands the model its set.
    use_effect(move || {
        driver.resolve();
    });
    // The filter in the sheet starts from the one applied, which a kept page brings back.
    let mut filter = use_signal(|| driver.model.peek().filter().clone());
    let mut filter_open = use_signal(|| false);
    let mut hint_open = use_signal(|| false);

    let state = driver.model.read();
    let title = state.title();
    let unnamed = state.is_unnamed();
    let facts = state.facts();
    let status = state.status();
    let ghosts = state.first_page_count();
    let cards = state.cards().to_vec();
    let has_more = state.has_more();
    let page_failed = state.page_failed();
    let dealt_from = state.dealt_from();
    let message = state.message();
    let view = BrowseView {
        pile: state.pile(),
        window: state.window().to_vec(),
        message: message.unwrap_or(set_cards::EMPTY),
        failed: state.pile_failed(),
    };
    let filtered = filter::shows_dot(state.filter());
    let filter_on = !state.filter().is_empty();
    drop(state);
    let mut apply_filter = move |applied: CardQueryBuilder| {
        filter.set(applied.clone());
        dispatch(set_cards::Action::Filter(Box::new(applied)));
    };
    let reset_filter = move |()| {
        let blank = draft::plain_reset(&filter.peek());
        apply_filter(blank);
    };

    // Swiping, the set's name heads the header bar, as a browse of search results does.
    let header_title = swiping.then(|| title.clone());
    let body = if swiping {
        rsx! {
            h1 { class: "sr-only", "{title}" }
            BrowseSwipe {
                view,
                entering: driver.entering,
                on_next: move |()| dispatch(set_cards::Action::Next),
                on_back_one: move |()| dispatch(set_cards::Action::BackOne),
                on_send_to: move |()| dispatch(set_cards::Action::SendTo { signed_in: driver.signed_in() }),
                on_retry: move |()| dispatch(set_cards::Action::Retry),
            }
        }
    } else {
        let grid = rsx! {
            SetCardsGrid {
                status,
                cards,
                dealt_from,
                has_more,
                page_failed,
                message,
                message_class: "card-page-message",
                ghosts,
                on_action: dispatch,
                on_clear: reset_filter,
            }
        };
        rsx! {
            div { class: "screen-content content-enter card-page-list",
                // The header carries no title here, so the page's title holds the set hint's ?.
                if unnamed {
                    SetTitleGhost { on_hint: move |()| hint_open.set(true) }
                    SetFactsGhost {}
                } else {
                    ScreenTitle { title, on_hint: move |()| hint_open.set(true) }
                }
                if let Some(row) = facts {
                    SetFacts { row }
                }
                {grid}
            }
            div { class: "action-dock action-dock-right",
                DockFilter {
                    label: "Filter",
                    dot: filtered,
                    active: filter_on,
                    onclick: move |()| filter_open.set(true),
                    on_reset: reset_filter,
                }
            }
            CardFilterPanel {
                open: filter_open,
                filter,
                config: SheetConfig::default(),
                on_apply: apply_filter,
            }
        }
    };

    // Swiping, the hint names the swipe mode's own moves and dock keys instead of the page's.
    let hint = if swiping {
        browse_swipe::content(
            set_hint::TITLE,
            DeckLayout::Narrow,
            driver.send_to.offered(),
        )
    } else {
        set_hint::content()
    };

    rsx! {
        div { class: "screen",
            ScreenHeader {
                back: move |()| navigator.go_back(),
                title: header_title,
                title_ghost: unnamed,
                on_hint: move |()| hint_open.set(true),
            }
            {body}
        }
        ContentHintDialog { open: hint_open, content: hint }
    }
}
