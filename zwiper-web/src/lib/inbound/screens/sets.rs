//! The Sets page and a set's page on the web, over the shared `set_list` and `set_cards` models.
//!
//! The Sets page lists every set newest first by year, from the root's catalog, and is open signed out. A set's page shows its cards in the card results grid in collector number order, keyed as the card search's results are (the same card grid, `f` and `/` opening the filter), with the dock's funnel opening the card filter; a card tapped, or Enter on the cursor's, opens swipe mode (`?swipe=<card id>`, the address following the card on screen) on it to go through the set one card at a time, and Back, the header's too, finds the set's grid with the cursor on the last card seen, from a shared swipe link as well. Swipe mode draws as Add does: the stats column at the left from its width up, the card, its details docked on a wide window, the eye opening them in a drawer on a phone, with Next and Back one, Send to and the eye in the dock, and the swipe screens' keys. A set's page is open signed out too, Send to asking for a login. Back to it finds its cards, filter and place as they were.

use components::deck_cursor::use_row_list_cursor;
use components::hint::ContentHintDialog;
use components::keys::use_page_keys;
use components::results_place::{self, use_grid_place};
use components::{
    DockFilter, SendTo, SetCardsGrid, SetFacts, SetFactsGhost, SetList, SetTitleGhost,
    focus_card_search, use_kept, use_kept_scroll, use_set_page_chips,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_ui::filter::draft::{self, SheetConfig};
use zwipe_ui::hint::one_time::DeckLayout;
use zwipe_ui::hint::{browse_swipe, set_page as set_hint};
use zwipe_ui::screens::set_cards::{self, Destination};
use zwipe_ui::screens::set_list::{self, Catalog};
use zwipe_ui::telemetry::vocabulary::Screen;
use zwipe_ui::{filter, stack};

use crate::inbound::card_filter::CardFilterPanel;
use crate::inbound::cards::browse_swipe::{BrowseSwipe, BrowseView};
use crate::inbound::cards::card_grid::{CardGridHost, CardGridKeys, use_card_grid};
use crate::inbound::cards::card_keys::send_card;
use crate::inbound::cards::send_to::{SendToHost, use_send_to};
use crate::inbound::catalog::CatalogCache;
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
use crate::inbound::chrome::shortcuts::{self, ShortcutsScreen};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::chrome::toast;
use crate::inbound::remembered::use_remembered;
use crate::inbound::router::Route;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;
use crate::outbound::view_memory::ViewMemory;

/// An anchor inside the box the Sets list scrolls in.
const LIST_SCROLLERS: [&str; 1] = [".set-list"];

/// `/sets`: every set, newest first by year.
#[component]
pub fn Sets() -> Element {
    telemetry::use_telemetry_screen(Screen::Card);
    let navigator = use_navigator();
    let cache: CatalogCache = use_context();
    let client: Signal<ZwipeClient> = use_context();
    // The years picked and folded and the search stay for the tab's session, so a reload and a revisit find them as left.
    let model = use_remembered(
        "sets model".to_owned(),
        set_list::State::new,
        set_list::State::parts,
        set_list::State::from_parts,
    );
    let years_open = use_signal(|| false);
    let search = use_remembered(
        "sets search".to_owned(),
        String::new,
        Clone::clone,
        |search: String| Some(search),
    );
    let hint_open = use_one_time_hint(OneTimeHint::SetList);
    let mut hint_again = hint_open;
    // `f` opens the Year popout, as it opens the filter on the card screens; Shift+H lists it.
    use_offer_shortcuts(ShortcutsScreen::Sets);
    use_row_list_cursor("sets");
    // This screen's keys sit over the nav search's, so `/` is passed on to it here.
    use_page_keys(Callback::new(move |key: String| {
        if key == zwipe_ui::shortcuts::CARD_SEARCH_KEY {
            focus_card_search();
        } else if shortcuts::card_key(&key) == Some(shortcuts::CardKey::Filter) {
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
    // Back from a set finds the list scrolled where it was.
    let listed = use_memo(move || matches!(Catalog::from(&*cache.0.read()), Catalog::Loaded(_)));
    use_kept_scroll("set-list scroll", &LIST_SCROLLERS, listed.into());

    let body = model
        .read()
        .body(Catalog::from(&*cache.0.read()), &search.read());
    rsx! {
        ScreenFrame {
            title: set_list::TITLE.to_owned(),
            rows_in: listed(),
            on_hint: move |()| hint_again.set(true),
            div { class: "screen-content content-enter",
                SetList {
                    body,
                    class: "web-deck-list",
                    years_open,
                    search,
                    on_action: dispatch,
                    href: Callback::new(|code: String| {
                        Route::SetCards { code, swipe: None }.to_string().trim_end_matches('?').to_owned()
                    }),
                }
            }
        }
        OneTimeHintDialog { hint: OneTimeHint::SetList, open: hint_open }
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
            set_cards::Effect::Navigate(Destination::Swipe) => {
                let mut from_grid = self.from_grid;
                from_grid.set(true);
                self.navigator.push(self.swipe_route());
            }
            set_cards::Effect::Navigate(Destination::Login) => {
                // As Shift+P on the grid: Create account, which comes back to the card's Send to.
                let card = self.model.peek().current().cloned();
                if let Some(card) = card {
                    send_card(self.send_to, self.navigator, card);
                }
            }
            set_cards::Effect::Toast(t) => toast::raise(self.toasts, &t),
        }
    }
}

/// Drops a bare trailing `?` from the address in place, keeping the history entry's state.
const BARE_QUERY_JS: &str = "if (location.href.endsWith('?')) history.replaceState(history.state, '', location.href.slice(0, -1));";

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
    let wide = components::use_wide();
    // A chip of this set on a card here goes back to the set's page, as the header's Back does.
    use_set_page_chips(
        swiping,
        use_callback(move |()| driver.model.peek().code().to_owned()),
        use_callback(move |()| driver.back_to_grid()),
    );

    // The filter in the sheet starts from the one applied, which a kept page brings back.
    let mut filter = use_signal(|| driver.model.peek().filter().clone());
    // Back to the page finds the cards it kept, scrolled where they were; another set starts fresh, with the filter it was last left
    // with this session.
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
            let kept = ViewMemory::browser().load::<CardQueryBuilder>(&set_filter_slot(&code));
            dispatch(set_cards::Action::Open(code));
            if let Some(kept) = kept {
                filter.set(kept.clone());
                dispatch(set_cards::Action::Filter(Box::new(kept)));
            }
        }
    }));
    // Each set's filter is kept for the tab's session, so a reload or a later visit finds it.
    use_effect(move || {
        let model = driver.model.read();
        if !model.code().is_empty() {
            ViewMemory::browser().save(&set_filter_slot(model.code()), model.filter());
        }
    });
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
    // Swipe mode opens at the page's top, wherever the grid was scrolled to its card. The grid's
    // address drops the bare `?` the router prints for an unset `swipe`.
    use_effect(use_reactive!(|swiping| {
        document::eval(if swiping { TO_TOP_JS } else { BARE_QUERY_JS });
    }));
    // The catalog settling hands the model its set.
    use_effect(move || {
        driver.resolve();
    });
    let mut filter_open = use_signal(|| false);
    // The grid's cards, keyed as the card search's results are.
    let grid = use_card_grid(
        use_memo(move || driver.model.read().cards().to_vec()),
        driver.send_to,
    );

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
    let seen = state.seen().map(|c| c.scryfall_data.id);
    let view = BrowseView {
        pile: state.pile(),
        window: state.window().to_vec(),
        can_back_one: state.can_back_one(),
        message: message.unwrap_or(set_cards::EMPTY),
        failed: state.pile_failed(),
    };
    drop(state);
    let applied = filter.read().clone();
    let model = driver.model;
    let card_on_top = use_callback(move |()| model.peek().current().is_some());
    let mut apply_filter = move |applied: CardQueryBuilder| {
        filter.set(applied.clone());
        dispatch(set_cards::Action::Filter(Box::new(applied)));
    };
    let reset_filter = move |()| {
        let blank = draft::plain_reset(&filter.peek());
        apply_filter(blank);
    };

    let body = if swiping {
        rsx! {
            BrowseSwipe {
                view,
                entering: driver.entering,
                card_on_top,
                on_next: move |()| dispatch(set_cards::Action::Next),
                on_back_one: move |()| dispatch(set_cards::Action::BackOne),
                on_send_to: move |()| dispatch(set_cards::Action::SendTo { signed_in: session.peek().is_some() }),
                on_retry: move |()| dispatch(set_cards::Action::Retry),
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
                ghosts,
                on_action: dispatch,
                on_clear: reset_filter,
                faces: grid.faces(),
            }
        };
        rsx! {
            // The facts sit under the title, on its left edge at every width.
            if let Some(row) = facts {
                div { class: "web-set-facts", SetFacts { row } }
            } else if unnamed {
                div { class: "web-set-facts", SetFactsGhost {} }
            }
            div { class: "screen-content content-enter web-card-list", {shown} }
            CardGridKeys {
                grid,
                screen: ShortcutsScreen::SetCards,
                cursor_at: seen,
                on_page_key: move |key: String| match shortcuts::card_key(&key) {
                    _ if status == set_cards::Status::Unknown => {}
                    Some(shortcuts::CardKey::Filter) => filter_open.set(true),
                    Some(shortcuts::CardKey::FilterByName) => components::open_at_name(filter_open),
                    Some(shortcuts::CardKey::Details | shortcuts::CardKey::Flip) | None => {}
                },
            }
            CardGridHost { grid }
            // An unknown set has nothing to filter, so it has no dock.
            if status != set_cards::Status::Unknown {
            div { class: "action-dock action-dock-right",
                DockFilter {
                    label: "Filter",
                    dot: filter::shows_dot(&applied),
                    active: !applied.is_empty(),
                    onclick: move |()| filter_open.set(true),
                    on_reset: reset_filter,
                }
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

    // No set has the code: a missing page's dead end under the frame's "Set not found", a title
    // that names no set, so it moves to the header on a phone as a 404's does.
    let unknown = status == set_cards::Status::Unknown;
    let body = if unknown {
        rsx! {
            div { class: "screen-content",
                div { class: "web-dead-end content-enter",
                    p { class: "web-dead-end-line", {set_cards::UNKNOWN} }
                }
            }
        }
    } else {
        body
    };

    // Swiping, the hint names the swipe mode's own moves and dock keys instead of the page's.
    let hint = if swiping {
        let layout = if wide() {
            DeckLayout::Wide
        } else {
            DeckLayout::Narrow
        };
        browse_swipe::content(set_hint::TITLE, layout, driver.send_to.offered())
    } else {
        set_hint::content()
    };

    rsx! {
        // The set's name heads its page at every width, and while swiping it goes up to the
        // header where the header holds the title, so the card stands where every swipe
        // screen's does.
        ScreenFrame {
            title,
            named: !unknown && !swiping,
            // Until the set's name is in, a bar holds its place, here or in the header.
            titled: unnamed && !swiping,
            title_ghost: unnamed,
            on_back: swiping.then(|| Callback::new(move |()| driver.back_to_grid())),
            on_hint: move |()| hint_open.set(true),
            if unnamed && !swiping {
                SetTitleGhost { on_hint: move |()| hint_open.set(true) }
            }
            {body}
        }
        ContentHintDialog { open: hint_open, content: hint }
        SendToHost { send_to: driver.send_to }
    }
}

/// The slot a set page's filter is kept under for the tab's session, by the set's code in any case.
fn set_filter_slot(code: &str) -> String {
    format!("set filter {}", code.to_ascii_lowercase())
}
