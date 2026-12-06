//! The Sets page and a set's page on the web, over the shared `set_list` and `set_cards` models.
//!
//! The Sets page lists every set newest first by year, from the root's catalog, and is open signed out. A set's page shows its cards in the card results grid in collector number order, with the dock's funnel opening the card filter and Swipe going through the same cards one at a time (`?swipe=1`). Swipe mode draws as the card page does: the card in the middle and its details docked on a wide window, the eye opening them in a drawer on a phone, with Next and Back one, Send to, Create deck for a card that can lead and the eye in the dock, and the swipe screens' keys. A set's page is open signed out too, Send to and Create deck asking for a login. Back to it finds its cards, filter and place as they were.

use components::deck_cursor::use_card_grid_cursor;
use components::icons::{DockIcon, LAYERS, SEND};
use components::keys::{use_page_keys, use_page_keys_through};
use components::results_place::{self, use_results_scroll};
use components::swipe_stack::{
    self, Swipe, SwipeControl, SwipeDock, SwipeStack, use_browse_keys, use_swipe_control,
};
use components::{
    CREATE_DECK, CardDetailsPanel, CardSkeleton, CreateDeckFrom, DockEye, DockFilter,
    SEND_TO_ACTION, SendTo, SetCardsGrid, SetList, SetPile, SheetFrame, SheetWide, Surface,
    USER_PLUS, use_details_eye, use_kept, use_wide,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{Toasts, use_toast};
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_ui::filter::draft::SheetConfig;
use zwipe_ui::hint::Role;
use zwipe_ui::screens::set_cards::{self, Destination, Status};
use zwipe_ui::screens::set_list::{self, Catalog};
use zwipe_ui::telemetry::vocabulary::Screen;
use zwipe_ui::{filter, stack};

use crate::inbound::card_filter::CardFilterPanel;
use crate::inbound::cards::card_info::{
    CardDetailsSheet, DETAILS_DRAWER_CLASS, THROUGH_DRAWER_KEYS,
};
use crate::inbound::cards::card_row::{CardOverlaysHost, use_card_overlays};
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::row_keys::keyed_card;
use crate::inbound::cards::send_to::{SendToHost, use_send_to};
use crate::inbound::cards::swipe_confirm::SwipeScreenChips;
use crate::inbound::catalog::CatalogCache;
use crate::inbound::chrome::shortcuts::{
    self, SetGridKey, Shortcut, ShortcutsScreen, set_grid_key,
};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::session::return_to;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;

/// `/sets`: every set, newest first by year.
#[component]
pub fn Sets() -> Element {
    telemetry::use_telemetry_screen(Screen::Card);
    let navigator = use_navigator();
    let cache: CatalogCache = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let model = use_kept("set-list model", set_list::State::new);
    let years_open = use_signal(|| false);
    let search = use_kept("set-list search", String::new);
    // `f` opens the Year popout, as it opens the filter on the card screens; Shift+H lists it.
    use_offer_shortcuts(ShortcutsScreen::Sets);
    use_page_keys(Callback::new(move |key: String| {
        if shortcuts::card_key(&key) == Some(shortcuts::CardKey::Filter) {
            let mut years_open = years_open;
            years_open.set(true);
        }
    }));
    let dispatch = move |action: set_list::Action| {
        let mut model = model;
        let effects = model.write().update(action);
        for effect in effects {
            match effect {
                set_list::Effect::EnsureCatalog => cache.ensure_set_catalog(client),
                set_list::Effect::Navigate(set_list::Destination::Set(code)) => {
                    navigator.push(Route::SetCards { code, swipe: None });
                }
            }
        }
    };
    use_hook(move || dispatch(set_list::Action::Load));

    let body = model
        .read()
        .body(Catalog::from(&*cache.0.read()), &search.read());
    rsx! {
        ScreenFrame { title: set_list::TITLE.to_owned(),
            div { class: "screen-content content-enter",
                SetList { body, class: "web-deck-list", years_open, search, on_action: dispatch }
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
    navigator: Navigator,
    toasts: Toasts,
    send_to: SendTo,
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
                entering.set(Some(side));
            }
            set_cards::Effect::OpenSendTo(card) => self.send_to.open_with(*card, false),
            set_cards::Effect::Navigate(to) => {
                self.navigator.push(match to {
                    Destination::Printing { slug, id } => Route::CardPrinting {
                        slug,
                        id,
                        open: None,
                        printing: None,
                    },
                    Destination::Login => {
                        // Sign-in comes back to the card on screen.
                        return_to::remember(&Route::SetCards {
                            code: self.model.peek().code().to_owned(),
                            swipe: Some("1".to_owned()),
                        });
                        Route::Login {}
                    }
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
        navigator,
        toasts: use_toast(),
        send_to: use_send_to(),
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
    // The filter in the sheet starts from the one applied, which a kept page brings back.
    let mut filter = use_signal(|| driver.model.peek().filter().clone());
    let mut filter_open = use_signal(|| false);
    let show_details = use_signal(|| false);
    let eye = use_details_eye(show_details, Surface::Window);
    let docked = use_wide();
    let mut printing_open = use_signal(|| false);
    let control = use_swipe_control();
    // The grid's lifted card.
    let overlays = use_card_overlays();

    let state = driver.model.read();
    let title = state.title();
    let status = state.status();
    let cards = state.cards().to_vec();
    let has_more = state.has_more();
    let page_failed = state.page_failed();
    let dealt_from = state.dealt_from();
    let message = state.message();
    let pile = state.pile();
    let window = state.window().to_vec();
    let current = state.current().cloned();
    let offers_create = state.offers_create();
    let can_back_one = state.can_back_one();
    drop(state);
    let has_card = current.is_some();
    let applied = filter.read().clone();

    // The swipe screen's keys, as on Add: the arrows and `hjkl` move through the cards, `i` lifts
    // the card, `v` flips it, `d` shows its details, `p` its printings, Shift+P sends it.
    let model = driver.model;
    let card_on_top = use_callback(move |()| model.peek().current().is_some());
    let back_one = use_callback(move |()| dispatch(set_cards::Action::BackOne));
    let on_key = use_callback(move |key: String| {
        let on_top = card_on_top.call(());
        match shortcuts::swipe_screen_shortcut(&key) {
            Some(Shortcut::Image) => control.lift(),
            Some(Shortcut::Flip) => swipe_stack::flip_top_card(),
            Some(Shortcut::Details) if on_top => eye.press(),
            Some(Shortcut::Printings) if on_top => printing_open.set(true),
            Some(Shortcut::SendTo) if on_top => dispatch(set_cards::Action::SendTo {
                signed_in: session.peek().is_some(),
            }),
            Some(
                Shortcut::Swipe(_)
                | Shortcut::Details
                | Shortcut::Printings
                | Shortcut::SendTo
                | Shortcut::Filter
                | Shortcut::FilterByName
                | Shortcut::Refresh
                | Shortcut::Synergy,
            )
            | None => {}
        }
    });

    let create_from: Option<CreateDeckFrom> = try_use_context();
    let code_for_swipe = code;
    let body = if swiping {
        rsx! {
            div { class: "screen-content content-enter web-cards-swipe web-card-page {eye.body_class()}",
                div { class: "web-cards-swipe-main",
                    div { class: "form-container web-set-swipe",
                        // The set's name at the card's top on a wide window, as each swipe screen
                        // names itself.
                        SwipeScreenChips { title: title.clone(), tone: Role::Primary, confirm: None }
                        SetPile {
                            pile,
                            message,
                            on_action: dispatch,
                            loading: rsx! { CardSkeleton {} },
                            stack: rsx! {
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
            SetSwipeKeys { control, card_on_top, on_undo: back_one, on_key }
            SwipeDock {
                control,
                buttons: vec![(Swipe::Left, set_cards::NEXT), (Swipe::Down, set_cards::BACK_ONE)],
                card_on_top: has_card,
                can_undo: can_back_one,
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
                    if let (Some(create), Some(card)) = (create_from.filter(|_| offers_create), current.clone()) {
                        button {
                            class: "action-dock-btn",
                            "aria-label": CREATE_DECK,
                            title: CREATE_DECK,
                            onclick: move |_| create.0.call(card.clone()),
                            DockIcon { path: USER_PLUS }
                        }
                    }
                    DockEye { eye, disabled: !has_card }
                },
            }
            if let Some(card) = current {
                if !docked() {
                    SheetFrame { wide: SheetWide::Modal,
                        CardDetailsSheet {
                            open: show_details,
                            card: card.clone(),
                            on_image: move |_| control.lift(),
                            on_printings: move |()| printing_open.set(true),
                        }
                    }
                }
                PrintingSheet { card, open: printing_open }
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
                message_class: "web-card-message",
                on_action: dispatch,
            }
        };
        rsx! {
            div { class: "screen-content content-enter web-card-list", {grid} }
            SetGridKeys { filter_open, model: driver.model, preview: overlays.preview }
            CardOverlaysHost { overlays }
            div { class: "action-dock action-dock-right",
                button {
                    class: "action-dock-btn",
                    "aria-label": set_cards::SWIPE,
                    title: set_cards::SWIPE,
                    disabled: status != Status::Loaded,
                    onclick: move |_| {
                        dispatch(set_cards::Action::StartSwipe);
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
        SendToHost { send_to: driver.send_to }
    }
}

/// The set swipe's keys, mounted only while it shows: the arrows and `hjkl` through `control` as [`use_browse_keys`] plays them (back one calls `on_undo` past the last card, as the dock's Back one does) and the letters to `on_key`, `v` still reaching it from the open details drawer.
#[component]
fn SetSwipeKeys(
    control: SwipeControl,
    card_on_top: Callback<(), bool>,
    on_undo: Callback<()>,
    on_key: Callback<String>,
) -> Element {
    use_browse_keys(control, card_on_top, on_undo);
    use_page_keys_through(DETAILS_DRAWER_CLASS, &THROUGH_DRAWER_KEYS, on_key);
    rsx! {}
}

/// The set grid's keys, mounted only while it shows and offered on Shift+H: the card search
/// results' cursor walks the cards as laid out, Enter opening the cursor's card, `i` lifts the
/// cursor's card (else the hovered one) in `preview` as the swipe stack's `i` does, `f` opens the
/// filter and `/` opens it at the name. The lift sets down on Esc or `i`, the cursor where it was.
#[component]
fn SetGridKeys(
    filter_open: Signal<bool>,
    model: Signal<set_cards::State>,
    mut preview: Signal<Option<(ScryfallData, usize)>>,
) -> Element {
    use_card_grid_cursor(None);
    use_offer_shortcuts(ShortcutsScreen::SetCards);
    use_page_keys(Callback::new(move |key: String| match set_grid_key(&key) {
        Some(SetGridKey::Filter) => filter_open.set(true),
        Some(SetGridKey::FilterByName) => components::open_at_name(filter_open),
        Some(SetGridKey::Image) => {
            spawn(async move {
                let cards = model.peek().cards().to_vec();
                if let Some(card) = keyed_card(&cards).await {
                    preview.set(Some((card.scryfall_data, 0)));
                }
            });
        }
        None => {}
    }));
    rsx! {}
}

#[cfg(test)]
mod tests {
    /// The page's source, for the grid's wiring.
    const SOURCE: &str = include_str!("sets.rs");

    /// The grid's `i` lifts the cursor's card, else the hovered one, in the page's card lift.
    #[test]
    fn i_lifts_the_grid_s_cursor_card() {
        let (_, keys) = SOURCE
            .split_once("fn SetGridKeys(")
            .unwrap_or_else(|| panic!("the grid's keys"));
        assert!(keys.contains("use_offer_shortcuts(ShortcutsScreen::SetCards);"));
        assert!(keys.contains("keyed_card(&cards).await"));
        assert!(keys.contains("preview.set(Some((card.scryfall_data, 0)));"));
        assert!(
            SOURCE.contains("CardOverlaysHost { overlays }"),
            "the lift is mounted"
        );
    }
}
