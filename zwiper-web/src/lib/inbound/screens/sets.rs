//! The Sets page and a set's page on the web, over the shared `set_list` and `set_cards` models.
//!
//! The Sets page lists every set newest first by year, from the root's catalog, and is open signed out. A set's page shows its cards in the card results grid in collector number order, with the dock's funnel opening the card filter and Swipe going through the same cards one at a time (`?swipe=1`). Swipe mode draws as the card page does: the card in the middle and its details docked on a wide window, the eye opening them in a drawer on a phone, with Next and Back one, Send to, Create deck for a card that can lead and the eye in the dock. The page keeps its cards and place while a card opens over it, so Back finds them as they were.

use components::icons::{DockIcon, LAYERS, SEND};
use components::list_end::{ListEnd, use_list_end};
use components::results_place::{self, use_results_scroll};
use components::swipe_stack::{Swipe, SwipeDock, SwipeStack, use_swipe_control};
use components::{
    CardDetailsPanel, CardResultsGrid, CardResultsGridGhost, CardSkeleton, DockEye, DockFilter,
    LoadFailed, SEND_TO_ACTION, SendTo, SetList, SheetFrame, SheetWide, Surface, USER_PLUS,
    use_details_eye, use_kept, use_wide,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::deck::DeckProfile;
use zwipe_ui::filter::draft::SheetConfig;
use zwipe_ui::screens::set_cards::{self, Destination, Pile, Status};
use zwipe_ui::screens::set_list::{self, Catalog};
use zwipe_ui::telemetry::vocabulary::Screen;
use zwipe_ui::{filter, stack};

use crate::inbound::caches::CreateDeckSeed;
use crate::inbound::card_filter::CardFilterPanel;
use crate::inbound::cards::card_info::CardDetailsSheet;
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::catalog::CatalogCache;
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::screens::playstyle::suggestions::use_deck_profiles;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;

/// `/sets`: every set, newest first by year.
#[component]
pub fn Sets() -> Element {
    telemetry::use_telemetry_screen(Screen::Card);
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
                    navigator.push(Route::SetCards { code, swipe: None });
                }
                set_list::Effect::Toast(t) => toast::raise(toasts, &t),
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
        ScreenFrame { title: set_list::TITLE.to_owned(),
            div { class: "screen-content content-enter",
                SetList { body, class: "web-deck-list", on_action: dispatch }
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
    authed: Authed,
    navigator: Navigator,
    toasts: Toasts,
    send_to: SendTo,
    seed: CreateDeckSeed,
    /// The top card's entrance after a step back, until the stack says it has come in.
    entering: Signal<Option<stack::Direction>>,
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
                entering.set(Some(side));
            }
            set_cards::Effect::OpenSendTo(card) => self.send_to.open_with(*card, false),
            set_cards::Effect::SeedCommander(card) => {
                let mut slot = self.seed.0;
                slot.set(Some(*card));
            }
            set_cards::Effect::Navigate(to) => {
                self.navigator.push(match to {
                    Destination::Printing { slug, id } => Route::CardPrinting {
                        slug,
                        id,
                        open: None,
                        printing: None,
                    },
                    Destination::CreateDeck => Route::CreateDeck {},
                    Destination::Login => Route::Login {},
                });
            }
            set_cards::Effect::Toast(t) => toast::raise(self.toasts, &t),
        }
    }
}

/// `/sets/<code>`, with `?swipe=1` for swipe mode.
#[component]
pub fn SetCards(code: String, swipe: Option<String>) -> Element {
    telemetry::use_telemetry_screen(Screen::Card);
    let navigator = use_navigator();
    let session: Signal<Option<Session>> = use_context();
    let driver = Driver {
        model: use_kept("set-cards model", set_cards::State::new),
        cache: use_context(),
        client: use_context(),
        authed: use_authed(),
        navigator,
        toasts: use_toast(),
        send_to: use_context(),
        seed: use_context(),
        entering: use_signal(|| None),
    };
    let dispatch = move |action: set_cards::Action| driver.dispatch(action);
    let deck_profiles: Signal<Option<Vec<DeckProfile>>> = use_deck_profiles();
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
    let eye = use_details_eye(show_details, Surface::Window);
    let docked = use_wide();
    let mut printing_open = use_signal(|| false);
    let control = use_swipe_control();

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
    drop(state);
    let has_card = current.is_some();
    let applied = filter.read().clone();

    let create = move || {
        let verified = session
            .peek()
            .as_ref()
            .is_none_or(|s| s.user.email_verified_at.is_some());
        let deck_count = deck_profiles.peek().as_ref().map_or(0, Vec::len);
        dispatch(set_cards::Action::CreateDeck {
            signed_in: session.peek().is_some(),
            verified,
            deck_count,
        });
    };

    let code_for_swipe = code;
    let body = if swiping {
        rsx! {
            div { class: "screen-content content-enter web-cards-swipe web-card-page {eye.body_class()}",
                div { class: "web-cards-swipe-main",
                    div { class: "form-container web-set-swipe",
                        match pile {
                            Pile::Showing => rsx! {
                                SwipeStack {
                                    cards: window,
                                    allowed: vec![Swipe::Left, Swipe::Down],
                                    control,
                                    entering: (driver.entering)(),
                                    on_entered: move |()| {
                                        let mut entering = driver.entering;
                                        entering.set(None);
                                    },
                                    on_swipe: move |(swipe, _card): (Swipe, _)| match swipe {
                                        Swipe::Left => dispatch(set_cards::Action::Next),
                                        Swipe::Down => dispatch(set_cards::Action::BackOne),
                                        Swipe::Right | Swipe::Up => {}
                                    },
                                }
                            },
                            Pile::Loading => rsx! { CardSkeleton {} },
                            Pile::End => rsx! {
                                div { class: "dict-empty",
                                    span { class: "chip-note", {set_cards::END} }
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
                if let Some(card) = current.clone().filter(|_| docked()) {
                    div { class: "web-swipe-details",
                        CardDetailsPanel {
                            key: "{card.scryfall_data.id}",
                            card,
                            send_to: false,
                            on_printings: move |()| printing_open.set(true),
                            on_image: move |()| control.lift(),
                        }
                    }
                }
            }
            SwipeDock {
                control,
                buttons: vec![(Swipe::Left, set_cards::NEXT), (Swipe::Down, set_cards::BACK_ONE)],
                card_on_top: has_card,
                on_undo: move |()| dispatch(set_cards::Action::BackOne),
                tail: rsx! {
                    button {
                        class: "action-dock-btn",
                        "aria-label": zwipe_ui::send_to::TITLE,
                        title: zwipe_ui::send_to::TITLE,
                        "data-action": SEND_TO_ACTION,
                        disabled: !has_card,
                        onclick: move |_| dispatch(set_cards::Action::SendTo { signed_in: session.peek().is_some() }),
                        DockIcon { path: SEND }
                    }
                    if offers_create {
                        button {
                            class: "action-dock-btn",
                            "aria-label": set_cards::CREATE_DECK,
                            title: set_cards::CREATE_DECK,
                            onclick: move |_| create(),
                            DockIcon { path: USER_PLUS }
                        }
                    }
                    span { class: "action-dock-divider" }
                    DockEye { eye, disabled: !has_card }
                },
            }
            if let Some(card) = current {
                if !docked() {
                    SheetFrame { wide: SheetWide::Modal,
                        CardDetailsSheet {
                            open: show_details,
                            card: card.clone(),
                            on_printings: move |()| printing_open.set(true),
                        }
                    }
                }
                PrintingSheet { card, open: printing_open }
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
                p { class: "web-card-message",
                    span { class: "chip-note", {message.unwrap_or(set_cards::EMPTY)} }
                }
            },
        };
        rsx! {
            div { class: "screen-content content-enter web-card-list", {grid} }
            div { class: "action-dock action-dock-right",
                button {
                    class: "action-dock-btn",
                    "aria-label": set_cards::SWIPE,
                    title: set_cards::SWIPE,
                    disabled: status != Status::Loaded,
                    onclick: move |_| {
                        dispatch(set_cards::Action::StartSwipe(None));
                        navigator.push(Route::SetCards { code: code_for_swipe.clone(), swipe: Some("1".to_owned()) });
                    },
                    DockIcon { path: LAYERS }
                }
                DockFilter {
                    label: "Filter",
                    dot: filter::shows_dot(&applied),
                    active: !applied.is_empty(),
                    onclick: move |()| filter_open.set(true),
                    on_reset: move |()| {
                        filter.set(CardQueryBuilder::new());
                        dispatch(set_cards::Action::Filter(Box::new(CardQueryBuilder::new())));
                    },
                    reset_label: "Reset filter",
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

    rsx! {
        ScreenFrame { title, titled: !swiping, {body} }
    }
}

/// Calls `on_end` as the grid's end scrolls near the view, while the grid shows.
#[component]
fn NextPageOnEnd(on_end: Callback<()>) -> Element {
    use_list_end(on_end);
    rsx! {}
}
