//! The Sets page and a set's page on the web, over the shared `set_list` and `set_cards` models.
//!
//! The Sets page lists every set newest first by year, from the root's catalog, and is open signed out. A set's page shows its cards in the card results grid in collector number order, keyed as the card search's results are (the same card grid, `f` and `/` opening the filter), with the dock's funnel opening the card filter; a card tapped, or Enter on the cursor's, opens swipe mode (`?swipe=<card id>`, the address following the card on screen) on it to go through the set one card at a time, and Back, the header's too, finds the set's grid with the cursor on the last card seen, from a shared swipe link as well. Swipe mode draws as Add does: the stats column at the left from its width up, the card, its details docked on a wide window, the eye opening them in a drawer on a phone, with Next and Back one, Send to, Create deck for a card that can lead and the eye in the dock, and the swipe screens' keys. A set's page is open signed out too, Send to and Create deck asking for a login. Back to it finds its cards, filter and place as they were.

use components::deck_cursor::use_row_list_cursor;
use components::icons::{DockIcon, SEND};
use components::keys::{use_page_keys, use_page_keys_through};
use components::results_place::{self, use_results_scroll};
use components::swipe_stack::{
    self, Swipe, SwipeControl, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::{
    CREATE_DECK, CardDetailsPanel, CardGhost, CardSkeleton, CardStatsFolds, CreateDeckFrom,
    DockEye, DockFilter, SEND_TO_ACTION, SendTo, SetCardsGrid, SetList, SetPile, SheetFrame,
    SheetWide, Surface, USER_PLUS, use_details_eye, use_kept, use_min_width, use_wide,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_ui::filter::draft::SheetConfig;
use zwipe_ui::hint::Role;
use zwipe_ui::screens::set_cards::{self, Destination};
use zwipe_ui::screens::set_list::{self, Catalog};
use zwipe_ui::telemetry::vocabulary::Screen;
use zwipe_ui::{filter, stack};

use crate::inbound::card_filter::CardFilterPanel;
use crate::inbound::cards::card_grid::{CardGridHost, CardGridKeys, use_card_grid};
use crate::inbound::cards::card_info::{
    CardDetailsSheet, DETAILS_DRAWER_CLASS, THROUGH_DRAWER_KEYS,
};
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::send_to::{SendToHost, use_send_to};
use crate::inbound::cards::swipe_confirm::SwipeScreenChips;
use crate::inbound::catalog::CatalogCache;
use crate::inbound::chrome::media::{FULL_NAV_PX, STATS_COLUMN_PX};
use crate::inbound::chrome::shortcuts::{self, Shortcut, ShortcutsScreen};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::screens::deck::cards::{SwipeDetailsGhost, SwipeStats};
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
    use_row_list_cursor("sets");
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
    /// Whether this screen's grid pushed swipe mode, so the entry before it is the grid.
    from_grid: Signal<bool>,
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

    /// The header's Back in swipe mode: the set's grid, its cursor on the card on screen. Back
    /// through history when the grid pushed swipe mode, so no entry repeats; else (a shared link,
    /// a reload) the grid takes swipe mode's place.
    fn back_to_grid(self) {
        let mut from_grid = self.from_grid;
        if *from_grid.peek() && self.navigator.can_go_back() {
            from_grid.set(false);
            self.navigator.go_back();
            return;
        }
        self.navigator.replace(Route::SetCards {
            code: self.model.peek().code().to_owned(),
            swipe: None,
        });
    }

    /// Swipe mode's address, naming the card on screen so a reload or a link resumes on it.
    fn swipe_route(self) -> Route {
        let model = self.model.peek();
        Route::SetCards {
            code: model.code().to_owned(),
            swipe: Some(
                model
                    .current()
                    .map_or_else(|| "1".to_owned(), |card| card.scryfall_data.id.to_string()),
            ),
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
                    Destination::Swipe => {
                        let mut from_grid = self.from_grid;
                        from_grid.set(true);
                        self.swipe_route()
                    }
                    Destination::Login => {
                        // Sign-in comes back to the card on screen.
                        return_to::remember(&self.swipe_route());
                        Route::Login {}
                    }
                });
            }
            set_cards::Effect::Toast(t) => toast::raise(self.toasts, &t),
        }
    }
}

/// Scrolls the page's box back to its top.
const TO_TOP_JS: &str =
    "document.querySelectorAll('.web-scroll-screen').forEach((e) => { e.scrollTop = 0; });";

/// `/sets/<code>`, with `?swipe=<card id>` for swipe mode on that card (any other value: where the pile is).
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
        from_grid: use_signal(|| false),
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
    // A reload or a link in swipe mode resumes on the address's card.
    use_effect(use_reactive!(|swipe| {
        if let Some(id) = swipe.as_deref().and_then(|s| Uuid::parse_str(s).ok()) {
            dispatch(set_cards::Action::Resume(id));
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
    let column = use_min_width(STATS_COLUMN_PX);
    // From the full header up the title sits on the line over the card.
    let titled = use_min_width(FULL_NAV_PX);
    // The grid's cards, keyed as the card search's results are.
    let grid = use_card_grid(
        use_memo(move || driver.model.read().cards().to_vec()),
        driver.send_to,
    );

    let state = driver.model.read();
    let title = state.title();
    let status = state.status();
    let cards = state.cards().to_vec();
    let has_more = state.has_more();
    let page_failed = state.page_failed();
    let dealt_from = state.dealt_from();
    let message = state.message();
    let pile = state.pile();
    let ended = pile == set_cards::Pile::End;
    let window = state.window().to_vec();
    let next = window.get(1).cloned();
    let current = state.current().cloned();
    let seen = state.seen().map(|c| c.scryfall_data.id);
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
    let body = if swiping {
        rsx! {
            // Add's layout: the stats column at the left from its width up, the card, its details
            // docked at the right, and the set's name as Add names itself, at the window's top left
            // or, from the full header up, on the line over the card, never on it.
            div { class: "screen-content card-swipe content-enter web-cards-swipe {eye.body_class()}",
                if !titled() {
                    SwipeScreenChips { title: title.clone(), tone: Role::Primary, confirm: None }
                }
                div { class: "web-cards-swipe-main",
                    div { class: "form-container web-set-swipe",
                        if titled() {
                            SwipeScreenChips { title: title.clone(), tone: Role::Primary, confirm: None }
                        }
                        SetPile {
                            pile,
                            message,
                            on_action: dispatch,
                            loading: rsx! { CardSkeleton {} },
                            end: rsx! { CardGhost { note: set_cards::END.to_owned() } },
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
                // Past the last card the stats and details hold their ghosts, so the page keeps its
                // layout around the pile's end.
                SwipeStats { card: current.clone(), next, loading: ended }
                if let Some(card) = current.clone().filter(|_| docked()) {
                    div { class: "web-swipe-details",
                        // A key remounts only in a list: one per card gives each card a fresh panel.
                        for card in [card] {
                            CardDetailsPanel {
                                key: "{card.scryfall_data.id}",
                                card: card.clone(),
                                send_to: false,
                                on_printings: move |()| printing_open.set(true),
                                on_image: move |()| control.lift(),
                                // Docked but too narrow for the stats column, the stats end the
                                // details, as on Add.
                                body_end: rsx! {
                                    if !column() {
                                        div { class: "card-details-stats",
                                            CardStatsFolds { card }
                                        }
                                    }
                                },
                            }
                        }
                    }
                } else if ended && docked() {
                    div { class: "web-swipe-details", SwipeDetailsGhost { leads: false } }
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
        let shown = rsx! {
            SetCardsGrid {
                status,
                cards,
                dealt_from,
                has_more,
                page_failed,
                message,
                message_class: "web-card-message",
                on_action: dispatch,
                faces: grid.faces(),
            }
        };
        rsx! {
            div { class: "screen-content content-enter web-card-list", {shown} }
            CardGridKeys {
                grid,
                screen: ShortcutsScreen::SetCards,
                cursor_at: seen,
                on_page_key: move |key: String| match shortcuts::card_key(&key) {
                    Some(shortcuts::CardKey::Filter) => filter_open.set(true),
                    Some(shortcuts::CardKey::FilterByName) => components::open_at_name(filter_open),
                    Some(shortcuts::CardKey::Details | shortcuts::CardKey::Flip) | None => {}
                },
            }
            CardGridHost { grid }
            div { class: "action-dock action-dock-right",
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
        ScreenFrame {
            title,
            titled: !swiping,
            on_back: swiping.then(|| Callback::new(move |()| driver.back_to_grid())),
            {body}
        }
        SendToHost { send_to: driver.send_to }
    }
}

/// The set swipe's keys, mounted only while it shows, and its shortcuts sheet. The arrows and
/// `hjkl` play their swipe on `control` as a drag that way does: left and `h` go Next, down, `j`
/// and `u` go Back one (calling `on_undo` past the last card, as the dock's Back one does), and up
/// and right, which no drag or dock button plays here, do nothing. The letters go to `on_key`,
/// `v` still reaching it from the open details drawer.
#[component]
fn SetSwipeKeys(
    control: SwipeControl,
    card_on_top: Callback<(), bool>,
    on_undo: Callback<()>,
    on_key: Callback<String>,
) -> Element {
    use_offer_shortcuts(ShortcutsScreen::SetSwipe);
    use_swipe_keys_or_undo(
        control,
        vec![Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down],
        card_on_top,
        on_undo,
    );
    use_page_keys_through(DETAILS_DRAWER_CLASS, &THROUGH_DRAWER_KEYS, on_key);
    rsx! {}
}

#[cfg(test)]
mod tests {
    /// The page's source, for the grid's wiring.
    const SOURCE: &str = include_str!("sets.rs");

    /// A card picked opens swipe mode on it, so the dock has no Swipe button; Back finds the grid's
    /// cursor on the last card seen; swipe mode draws Add's stats column and keeps the set's name
    /// off the card, at the window's top left or, from the full header up, on the line over it.
    #[test]
    fn a_picked_card_opens_set_swipe_in_add_s_layout() {
        let (code, _) = SOURCE
            .split_once("#[cfg(test)]")
            .unwrap_or_else(|| panic!("the page's code"));
        assert!(!code.contains("LAYERS"), "no Swipe button in the dock");
        assert!(
            code.contains("Destination::Swipe => {"),
            "a pick pushes swipe mode"
        );
        assert!(code.contains("cursor_at: seen,"));
        assert!(
            code.contains("dispatch(set_cards::Action::Resume(id));"),
            "a reload or a link resumes on the address's card"
        );
        assert!(
            code.contains("driver.navigator.replace(driver.swipe_route());"),
            "the address follows the card on screen, in place"
        );
        assert!(code.contains("SwipeStats { card: current.clone(), next, loading: ended }"));
        assert!(
            code.contains("SwipeDetailsGhost { leads: false }")
                && code.contains("end: rsx! { CardGhost { note: set_cards::END.to_owned() } },"),
            "past the last card the panes and the card hold their ghosts"
        );
        assert!(
            code.contains("if !column() {\n                                        div { class: \"card-details-stats\","),
            "below the column the stats end the details"
        );
        let (_, swipe) = SOURCE
            .split_once("screen-content card-swipe content-enter web-cards-swipe")
            .unwrap_or_else(|| panic!("Add's swipe classes"));
        let (outside, inside) = swipe
            .split_once("div { class: \"form-container web-set-swipe\",")
            .unwrap_or_else(|| panic!("the card column"));
        assert!(
            outside.contains("if !titled() {\n                    SwipeScreenChips"),
            "{outside}"
        );
        assert!(
            inside.contains("if titled() {\n                            SwipeScreenChips"),
            "{inside}"
        );
    }

    /// The header's Back in swipe mode always finds the set's grid: back through history when the
    /// grid pushed swipe mode, else the grid in swipe mode's place, as from a shared link.
    #[test]
    fn the_header_s_back_in_swipe_mode_finds_the_set_s_grid() {
        let (code, _) = SOURCE
            .split_once("#[cfg(test)]")
            .unwrap_or_else(|| panic!("the page's code"));
        assert!(
            code.contains(
                "on_back: swiping.then(|| Callback::new(move |()| driver.back_to_grid())),"
            ),
            "swipe mode gives the header its own Back"
        );
        let (_, back) = code
            .split_once("fn back_to_grid(self) {")
            .unwrap_or_else(|| panic!("the Back"));
        let (back, _) = back
            .split_once("\n    }\n")
            .unwrap_or_else(|| panic!("the Back's end"));
        assert!(
            back.contains("if *from_grid.peek() && self.navigator.can_go_back() {"),
            "{back}"
        );
        assert!(back.contains("self.navigator.go_back();"), "{back}");
        assert!(
            back.contains("self.navigator.replace(Route::SetCards {")
                && back.contains("swipe: None,"),
            "{back}"
        );
        assert!(
            code.contains("Destination::Swipe => {\n                        let mut from_grid = self.from_grid;\n                        from_grid.set(true);"),
            "a pick marks the grid as the entry before swipe mode"
        );
    }

    /// The grid answers the card search results' keys, through the same grid.
    #[test]
    fn the_set_grid_is_the_shared_card_grid() {
        assert!(SOURCE.contains("screen: ShortcutsScreen::SetCards,"));
        assert!(SOURCE.contains("CardGridHost { grid }"));
        assert!(
            SOURCE.contains("faces: grid.faces(),"),
            "v turns the grid's cards"
        );
    }

    /// Swipe mode's keys play what its drags play: the stack allows left and down only, every
    /// arrow and `hjkl` key goes to it as itself (no remap of up and right onto Next and Back one),
    /// and it offers the set swipe's own shortcuts sheet while it shows.
    #[test]
    fn the_set_swipe_keys_match_its_drags_and_its_sheet_lists_them() {
        let code = SOURCE.split("#[cfg(test)]").next().unwrap_or_default();
        assert!(
            code.contains("allowed: vec![Swipe::Left, Swipe::Down],"),
            "the drags"
        );
        assert!(
            !code.contains("use_browse_keys"),
            "no remap of up and right"
        );
        let keys = code
            .split_once("fn SetSwipeKeys(")
            .map_or("", |(_, rest)| rest);
        assert!(
            keys.contains("use_offer_shortcuts(ShortcutsScreen::SetSwipe);"),
            "its own sheet: {keys}"
        );
        assert!(
            keys.contains("use_swipe_keys_or_undo(\n        control,\n        vec![Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down],"),
            "every arrow reaches the stack as itself: {keys}"
        );
    }
}
