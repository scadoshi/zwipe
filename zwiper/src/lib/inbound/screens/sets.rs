//! The Sets page and a set's page in the app, over the shared `set_list` and `set_cards` models.
//!
//! The Sets page lists every set newest first by year, from the app's catalog cache, and is open signed out. A set's page shows its cards in the card results grid in collector number order, with the dock's funnel opening the card filter and Swipe going through the same cards one at a time (`?swipe=1`), where the dock carries Send to, Create deck for a card that can lead and the details eye. The page keeps its cards and place when a card or another screen opens over it, so Back finds them as they were.

use components::icons::{DockIcon, EyeIcon, LAYERS, SEND};
use components::list_end::{ListEnd, use_list_end};
use components::results_place::{self, use_results_scroll};
use components::{
    CardResultsGrid, CardResultsGridGhost, DockFilter, LoadFailed, SEND_TO_ACTION, SendTo, SetList,
    Toasts, USER_PLUS, use_kept, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_ui::filter::draft::SheetConfig;
use zwipe_ui::screens::set_cards::{self, Destination, Pile, Status};
use zwipe_ui::screens::set_list::{self, Catalog};
use zwipe_ui::stack;

use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::card_filter::CardFilterPanel;
use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::interactions::swipe::SwipeStack;
use crate::inbound::components::interactions::swipe::config::SwipeConfig;
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::vocabulary::{Screen, screen};
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::inbound::screens::deck::card::components::card_info::{CardDetailsSheet, CardSkeleton};
use crate::inbound::screens::deck::card::components::printing_sheet::PrintingSheet;
use crate::inbound::screens::deck::create::CreateDeckCommanderSeed;

/// Pixels a swipe travels to commit.
const SWIPE_DISTANCE_PX: f64 = 90.0;
/// Pixels per millisecond a flick needs to commit.
const SWIPE_SPEED_PX_PER_MS: f64 = 2.5;

/// `/sets`: every set, newest first by year.
#[component]
pub fn Sets() -> Element {
    let navigator = use_navigator();
    let cache: CatalogCache = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let toasts = use_toast();
    let model = use_signal(set_list::State::new);
    let dispatch = move |action: set_list::Action| {
        let mut model = model;
        let effects = model.write().update(action);
        for effect in effects {
            match effect {
                set_list::Effect::EnsureCatalog => cache.ensure_set_catalog(client),
                set_list::Effect::Navigate(set_list::Destination::Set(code)) => {
                    navigator.push(Router::SetCards { code, swipe: None });
                }
                set_list::Effect::Toast(toast) => ui_toast::raise(toasts, toast),
            }
        }
    };
    use_hook(move || dispatch(set_list::Action::Load));
    let failed = use_memo(move || cache.0.read().set_catalog.is_failed());
    use_effect(move || {
        if failed() {
            dispatch(set_list::Action::CatalogFailed);
        }
    });

    let body = model.read().body(Catalog::from(&*cache.0.read()));
    rsx! {
        div { class: "screen",
            ScreenHeader { title: set_list::TITLE, back: move |()| navigator.go_back() }
            div { class: "screen-content content-enter",
                SetList { body, class: "app-set-list", on_action: dispatch }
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
    authed: Authed,
    navigator: Navigator,
    toasts: Toasts,
    send_to: SendTo,
    seed: CreateDeckCommanderSeed,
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
            set_cards::Effect::SearchCards { ticket, query } => {
                let authed = self.authed;
                spawn(async move {
                    let reply = authed
                        .run("load_set_cards", |c, s| async move {
                            c.search_cards(&query, &s).await
                        })
                        .await;
                    self.dispatch(match reply {
                        Some(cards) => set_cards::Action::Loaded { ticket, cards },
                        None => set_cards::Action::Failed { ticket },
                    });
                });
            }
            set_cards::Effect::Enter(side) => {
                let mut entering = self.entering;
                entering.set(Some(match side {
                    stack::Direction::Left => Direction::Left,
                    stack::Direction::Right => Direction::Right,
                    stack::Direction::Up => Direction::Up,
                }));
            }
            set_cards::Effect::OpenSendTo(card) => self.send_to.open_with(*card, false),
            set_cards::Effect::SeedCommander(card) => {
                let mut slot = self.seed.0;
                slot.set(Some(*card));
            }
            set_cards::Effect::Navigate(to) => {
                self.navigator.push(match to {
                    Destination::Printing { slug, id } => Router::CardPrinting { slug, id },
                    Destination::CreateDeck => Router::CreateDeck,
                    Destination::Login => Router::Login {},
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
        authed: use_authed(Screen::Card),
        navigator,
        toasts: use_toast(),
        send_to: use_context(),
        seed: use_context(),
        entering: use_signal(|| None),
    };
    let dispatch = move |action: set_cards::Action| driver.dispatch(action);
    let swiping = swipe.is_some();

    // Back to the page finds the cards it kept, scrolled where they were; another set starts fresh.
    let mut scroll = use_kept("set-cards scroll", || 0.0_f64);
    use_results_scroll(Callback::new(move |y: f64| scroll.set(y)));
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
    let mut filter = use_signal(CardQueryBuilder::new);
    let mut filter_open = use_signal(|| false);
    let show_details = use_signal(|| false);
    let mut printing_open = use_signal(|| false);
    let lift_top = use_signal(|| false);

    let state = driver.model.read();
    let title = state.title();
    let status = state.status();
    let cards = state.cards().to_vec();
    let has_more = state.has_more();
    let dealt_from = state.dealt_from();
    let message = state.message();
    let pile = state.pile();
    let window = state.window().to_vec();
    let current = state.current().cloned();
    let offers_create = state.offers_create();
    let no_card = current.is_none();
    let filtered = !state.filter().is_empty() || state.filter().sort().is_some();
    drop(state);

    let code_for_swipe = code;
    let start_swipe = move |at: Option<Uuid>| {
        dispatch(set_cards::Action::StartSwipe(at));
        navigator.push(Router::SetCards {
            code: code_for_swipe.clone(),
            swipe: Some("1".to_owned()),
        });
    };

    let body = if swiping {
        let swipe_config = SwipeConfig::new(
            vec![Direction::Left, Direction::Down],
            SWIPE_DISTANCE_PX,
            SWIPE_SPEED_PX_PER_MS,
        );
        rsx! {
            div { class: "screen-content card-swipe content-enter",
                div { class: "form-container",
                    match pile {
                        Pile::Showing => rsx! {
                            SwipeStack {
                                lift: Some(lift_top),
                                cards: window,
                                config: swipe_config,
                                entering: driver.entering,
                                on_swipe_left: move |_card: Card| dispatch(set_cards::Action::Next),
                                on_swipe_right: move |_card: Card| {},
                                on_swipe_up: move |_card: Card| {},
                                on_swipe_down: move |_card: Card| dispatch(set_cards::Action::BackOne),
                            }
                        },
                        Pile::Loading => rsx! { CardSkeleton {} },
                        Pile::End => rsx! {
                            div { class: "dict-empty",
                                span { class: "chip-note", {set_cards::END} }
                                button {
                                    class: "chip",
                                    onclick: move |_| dispatch(set_cards::Action::BackOne),
                                    {set_cards::BACK_ONE}
                                }
                            }
                        },
                        Pile::Empty => rsx! {
                            div { class: "dict-empty",
                                span { class: "chip-note", {message.unwrap_or(set_cards::EMPTY)} }
                            }
                        },
                    }
                }
            }
            div { class: "action-dock action-dock-right",
                button {
                    class: "action-dock-btn",
                    "aria-label": zwipe_ui::send_to::TITLE,
                    "data-action": SEND_TO_ACTION,
                    disabled: no_card,
                    onclick: move |_| dispatch(set_cards::Action::SendTo { signed_in: driver.signed_in() }),
                    DockIcon { path: SEND }
                }
                if offers_create {
                    button {
                        class: "action-dock-btn",
                        "aria-label": set_cards::CREATE_DECK,
                        onclick: move |_| {
                            let verified = driver
                                .session
                                .peek()
                                .as_ref()
                                .is_none_or(|s| s.user.email_verified_at.is_some());
                            dispatch(set_cards::Action::CreateDeck {
                                signed_in: driver.signed_in(),
                                verified,
                                deck_count: 0,
                            });
                        },
                        DockIcon { path: USER_PLUS }
                    }
                }
                span { class: "action-dock-divider" }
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
                PrintingSheet { host_screen: screen::CARD, card, open: printing_open }
            }
        }
    } else {
        let grid = match status {
            Status::Loaded => rsx! {
                NextPageOnEnd { on_end: move |()| dispatch(set_cards::Action::LoadMore) }
                CardResultsGrid {
                    title: title.clone(),
                    cards,
                    on_select: move |id: Uuid| dispatch(set_cards::Action::Pick(id)),
                    dealt_from,
                }
                if has_more {
                    ListEnd {}
                }
            },
            Status::Loading => rsx! { CardResultsGridGhost {} },
            Status::Failed => rsx! {
                LoadFailed {
                    message: set_cards::LOAD_FAILED,
                    on_retry: move |()| dispatch(set_cards::Action::Retry),
                }
            },
            Status::Unknown | Status::Empty => rsx! {
                p { class: "card-page-message",
                    span { class: "chip-note", {message.unwrap_or(set_cards::EMPTY)} }
                }
            },
        };
        rsx! {
            div { class: "screen-content content-enter card-page-list", {grid} }
            div { class: "action-dock action-dock-right",
                button {
                    class: "action-dock-btn",
                    "aria-label": set_cards::SWIPE,
                    disabled: status != Status::Loaded,
                    onclick: move |_| start_swipe(None),
                    DockIcon { path: LAYERS }
                }
                DockFilter {
                    label: "Filter",
                    dot: filtered,
                    onclick: move |()| filter_open.set(true),
                }
            }
            CardFilterPanel {
                open: filter_open,
                filter,
                config: SheetConfig::default(),
                quiet_reset: true,
                on_apply: move |applied: CardQueryBuilder| {
                    filter.set(applied.clone());
                    dispatch(set_cards::Action::Filter(Box::new(applied)));
                },
            }
        }
    };

    // The grid draws its own heading, so the header leaves the title out, as the card page's several cards do.
    let header = if swiping { title } else { String::new() };
    rsx! {
        div { class: "screen",
            ScreenHeader { title: header, back: move |()| navigator.go_back() }
            {body}
        }
    }
}

/// Calls `on_end` as the grid's end scrolls near the view, while the grid shows.
#[component]
fn NextPageOnEnd(on_end: Callback<()>) -> Element {
    use_list_end(on_end);
    rsx! {}
}
