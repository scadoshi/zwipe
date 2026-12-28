//! zwipe.net's Sets pages, the web app's signed-out Sets screens over the shared `set_list` and
//! `set_cards` models: every set newest first by year, a set's cards in the results grid in
//! collector number order with the card filter, and its swipe mode (`?swipe=<card id>`) to go
//! through the set one card at a time. Everything is read from the public card routes signed out;
//! nothing is written, and there is no Send to.

use components::deck_cursor::use_row_list_cursor;
use components::hint::{ContentHintDialog, HintButton, HintHost, guide_for_one_time};
use components::keys::{ShortcutsList, use_global_keys, use_offer_shortcuts, use_page_keys};
use components::{
    CardFilterPanel, CardGhost, DockFilter, LastRow, ScreenLoadFailed, ScreenTitle, SetCardsGrid,
    SetFacts, SetFactsGhost, SetList, SetTitleGhost, focus_card_search, open_at_name, raise_toast,
    replace_search_js, use_set_page_chips, use_toast,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::filter::draft::{self, SheetConfig};
use zwipe_ui::hint::{HintTopic, one_time, set_page as set_hint};
use zwipe_ui::screens::set_cards::{self, Destination};
use zwipe_ui::screens::set_list::{self, Catalog as SetCatalog};
use zwipe_ui::shortcuts::{self, CardKey};
use zwipe_ui::stores::catalog::Kind;
use zwipe_ui::toast::Toast;
use zwipe_ui::{filter, stack};

use crate::catalog::{SiteCatalog, use_set_chips};
use crate::components::browse_swipe::{BrowseSwipe, BrowseView};
use crate::components::card_grid::{CardGridHost, CardGridKeys, use_card_grid};
use crate::components::card_sources::{use_card_stats_source, use_meld_source};
use crate::components::{AppFailed, DeckPageStyle, PageMeta, ScreenStyle, use_tag_browser};
use crate::{EscBack, Footer, Hydrated, Nav, Route, api};

/// The browser tab's title before the page knows its set, the served page's too: the site's name
/// alone, which [`PageMeta`] gives no suffix.
const UNNAMED_TITLE: &str = "Zwipe";

/// The browser tab's title: the set's, or the served page's while its name is on the way, never the
/// code that stands in for it.
fn tab_title(title: &str, unnamed: bool) -> String {
    if unnamed || title.is_empty() {
        UNNAMED_TITLE.to_owned()
    } else {
        title.to_owned()
    }
}

/// Whether the grid's Filter dock shows. It waits for the app to be up, since the served page is
/// one for every address and can't tell a swipe link from the grid, and an unknown set has nothing
/// to filter.
fn shows_dock(hydrated: bool, swiping: bool, status: set_cards::Status) -> bool {
    hydrated && !swiping && status != set_cards::Status::Unknown
}

/// Scrolls the window back to its top, and takes off the mark `index.html` puts on a swipe link's
/// page until swipe mode is up.
const OPENED_JS: &str =
    "window.scrollTo(0, 0); document.documentElement.classList.remove('swipe-link');";

/// Swipe mode's column while its first card loads, in the page served for every set. The stylesheet
/// shows it only under the mark `index.html` puts on a swipe link's page, so the card's shape
/// stands where [`BrowseSwipe`] draws it before the app is up. It is [`CardGhost`](fn@CardGhost), sized by the
/// card's own rules, so the first card takes its box exactly.
#[component]
fn SwipeGhost() -> Element {
    rsx! {
        div { class: "zite-swipe zite-swipe-ghost", "aria-hidden": "true",
            div { class: "zite-swipe-main",
                div { class: "form-container web-set-swipe",
                    LastRow { said: None }
                    CardGhost {}
                }
            }
        }
    }
}

/// What a set's page shows when the app itself can't load, in the page served for every set: the
/// failed screen every page shows, where a failed pile draws it. It stands in [`SwipeGhost`]'s
/// place on a swipe link and in the grid's on a plain one. The stylesheet shows it only once
/// `index.html` has marked the page `app-failed`, and with no app to answer the press,
/// `index.html` reloads the page for its Retry.
#[component]
fn SwipeFailed() -> Element {
    rsx! {
        div { class: "zite-swipe zite-swipe-failed",
            div { class: "zite-swipe-main",
                div { class: "form-container web-set-swipe",
                    LastRow { said: None }
                    ScreenLoadFailed { message: set_cards::LOAD_FAILED, on_retry: move |()| {} }
                }
            }
        }
    }
}

/// Drops a bare trailing `?` from the address in place, keeping the history entry's state.
const BARE_QUERY_JS: &str = "if (location.href.endsWith('?')) history.replaceState(history.state, '', location.href.slice(0, -1));";

/// The Sets page's shortcuts: the web app's, the cursor over the sets, `f` for the Year popout and
/// `/` for the card search.
fn sets_shortcuts() -> ShortcutsList {
    ShortcutsList {
        groups: shortcuts::sets_groups(),
        note: None,
        claims_steps: true,
    }
}

/// `/sets/`: every set, newest first by year.
#[component]
pub fn Sets() -> Element {
    let cache: SiteCatalog = use_context();
    // The years and the search live in the address's query, as Guides' filter does, so Back from a
    // set and a reload find the list as it was left.
    let addressed = || set_list::State::from_route(&dioxus::history::history().current_route());
    let (opened, typed) = use_hook(addressed);
    let mut model = use_signal(|| opened);
    let years_open = use_signal(|| false);
    let mut search = use_signal(|| typed);
    // While the browser takes over the served page the route is the one it was built at, with no
    // query, so the address is read again before it is written and before the catalog is asked for.
    use_effect(move || {
        let (opened, typed) = addressed();
        model.set(opened);
        search.set(typed);
    });
    use_effect(move || {
        document::eval(&replace_search_js(&model.read().to_search(&search.read())));
    });
    let mut hint_open = use_signal(|| false);
    let on_hint = use_callback(move |()| hint_open.set(true));
    use_global_keys(Some(on_hint));
    use_offer_shortcuts(sets_shortcuts());
    use_row_list_cursor("sets");
    // The page's keys sit over the nav search's, so `/` is passed on to it here.
    use_page_keys(Callback::new(move |key: String| {
        if key == shortcuts::CARD_SEARCH_KEY {
            focus_card_search();
        } else if shortcuts::card_key(&key) == Some(CardKey::Filter) {
            let mut years_open = years_open;
            years_open.set(true);
        }
    }));
    let dispatch = move |action: set_list::Action| {
        let mut model = model;
        let effects = model.write().update(action);
        for effect in effects {
            match effect {
                set_list::Effect::EnsureCatalog => cache.ensure_set_catalog(),
                set_list::Effect::Navigate(set_list::Destination::Set(code)) => {
                    navigator().push(Route::SetCards { code, swipe: None });
                }
            }
        }
    };
    // The browser asks for the catalog; the prerendered page shows the list's ghost.
    use_effect(move || dispatch(set_list::Action::Load));

    let body = model
        .read()
        .body(SetCatalog::from(&*cache.0.read()), &search.read());
    rsx! {
        PageMeta {
            title: set_list::TITLE,
            description: "Every Magic: The Gathering set, newest first by year. Open a set to see its cards in collector number order and swipe through them.",
            path: "/sets/",
        }
        ScreenStyle {}
        Nav { title: set_list::TITLE.to_owned(), on_hint }
        main { id: "content", class: "page zite-sets content-enter",
            div { class: "zite-screen",
                ScreenTitle { title: set_list::TITLE.to_owned(), on_hint }
                if matches!(body, set_list::Body::Loading) {
                    AppFailed { message: set_list::LOAD_FAILED }
                }
                SetList {
                    body,
                    class: "zite-set-list",
                    years_open,
                    search,
                    on_action: dispatch,
                    href: Callback::new(|code: String| {
                        Route::SetCards { code, swipe: None }.to_string().trim_end_matches('?').to_owned()
                    }),
                }
            }
        }
        Footer {}
        div { class: "zite-layer",
            if let Some(content) = one_time::content_for(OneTimeHint::SetList) {
                ContentHintDialog {
                    open: hint_open,
                    content,
                    actions: guide_for_one_time(OneTimeHint::SetList),
                }
            }
        }
    }
}

/// The set page's model with the handles that perform its effects. Copy, so every handler and
/// task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<set_cards::State>,
    cache: SiteCatalog,
    /// The top card's entrance after a step back, until the stack says it has come in.
    entering: Signal<Option<stack::Direction>>,
    /// Whether this page's grid pushed swipe mode, so the entry before it is the grid.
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

    /// Back in swipe mode: the set's grid, its cursor on the card on screen. Back through history
    /// when the grid pushed swipe mode, so no entry repeats; else (a shared link, a reload) the
    /// grid takes swipe mode's place.
    fn back_to_grid(self) {
        let mut from_grid = self.from_grid;
        let nav = navigator();
        if *from_grid.peek() && nav.can_go_back() {
            from_grid.set(false);
            nav.go_back();
            return;
        }
        nav.replace(Route::SetCards {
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

    /// Performs one of the model's effects. Send to and its sign-in never come, since the page
    /// never offers them.
    fn perform(self, effect: set_cards::Effect) {
        match effect {
            set_cards::Effect::EnsureCatalog => {
                self.cache.ensure_set_catalog();
                self.resolve();
            }
            set_cards::Effect::SearchCards {
                ticket,
                code,
                query,
            } => {
                spawn(async move {
                    let reply = api::client().search_set_cards(&code, &query).await;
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
            set_cards::Effect::Navigate(Destination::Swipe) => {
                let mut from_grid = self.from_grid;
                from_grid.set(true);
                navigator().push(self.swipe_route());
            }
            set_cards::Effect::Navigate(Destination::Login)
            | set_cards::Effect::OpenSendTo(_)
            | set_cards::Effect::Toast(_) => {}
        }
    }
}

/// `/sets/<code>`, with `?swipe=<card id>` for swipe mode on that card (any other value: where the
/// pile is).
#[component]
pub fn SetCards(code: String, swipe: Option<String>) -> Element {
    let driver = Driver {
        model: use_signal(set_cards::State::new),
        cache: use_context(),
        entering: use_signal(|| None),
        from_grid: use_signal(|| false),
    };
    use_card_stats_source();
    use_meld_source();
    use_set_chips();
    let dispatch = move |action: set_cards::Action| driver.dispatch(action);
    // Swipe mode waits for the app to be up: the served page, prerendered once for every set, is
    // the grid's, and the browser's first render has to match it to hydrate.
    let hydrated = use_context::<Hydrated>().0;
    // No set has the code: there is nothing to swipe, so the page is the plain address's.
    let unknown = driver.model.read().status() == set_cards::Status::Unknown;
    let swiping = swipe.is_some() && hydrated() && !unknown;
    // A chip of this set on a card here goes back to the set's page, as the header's Back does.
    use_set_page_chips(
        swiping,
        use_callback(move |()| driver.model.peek().code().to_owned()),
        use_callback(move |()| driver.back_to_grid()),
    );

    // Another set starts fresh. The browser asks; the server's render draws the ghost.
    use_effect(use_reactive!(|code| {
        if !driver.model.peek().code().eq_ignore_ascii_case(&code) {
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
            navigator().replace(driver.swipe_route());
        }
    }));
    // Swipe mode opens at the page's top, wherever the grid was scrolled to its card.
    use_effect(use_reactive!(|swiping| {
        if swiping {
            document::eval(OPENED_JS);
        }
    }));
    // The grid's address drops the bare `?` the router prints for an unset `swipe`, on every
    // way in: the Sets list, a set chip, and Back from swipe mode.
    let shown_code = code.clone();
    use_effect(use_reactive!(|(swiping, shown_code)| {
        if !swiping && !shown_code.is_empty() {
            document::eval(BARE_QUERY_JS);
        }
    }));
    // The catalog settling hands the model its set.
    use_effect(move || {
        driver.resolve();
    });
    let cache = driver.cache;
    let mut filter = use_signal(|| driver.model.peek().filter().clone());
    let mut filter_open = use_signal(|| false);
    let grid = use_card_grid(use_memo(move || driver.model.read().cards().to_vec()));

    let mut hint_open = use_signal(|| false);
    let on_hint = use_callback(move |()| hint_open.set(true));
    use_global_keys(Some(on_hint));
    // The filter's `?` hints, as the web app's: one by the sheet's title, one in Roles and tags.
    let mut filter_hint_open = use_signal(|| false);
    let tag_browser = use_tag_browser();
    let toast = use_toast();
    let topic = use_signal(|| None::<HintTopic>);
    use_context_provider(|| topic);
    let state = driver.model.read();
    // Empty until the route's code is open, which the served page never is.
    let title = state.title();
    let unnamed = state.is_unnamed();
    let tab = tab_title(&title, unnamed);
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
    let path = format!("/sets/{}", code.to_lowercase());
    let back = use_callback(move |()| driver.back_to_grid());
    // Esc with nothing open leaves swipe mode, as the nav's Back square does.
    let esc_back = use_context::<EscBack>().0;
    use_effect(use_reactive!(|swiping| {
        let mut slot = esc_back;
        slot.set(swiping.then_some(back));
    }));
    use_drop(move || {
        let mut slot = esc_back;
        slot.set(None);
    });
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
                on_retry: move |()| dispatch(set_cards::Action::Retry),
            }
        }
    } else {
        rsx! {
            if let Some(row) = facts {
                div { class: "zite-set-facts", SetFacts { row } }
            } else if unnamed {
                div { class: "zite-set-facts", SetFactsGhost {} }
            }
            div { class: "zite-card-list",
                SetCardsGrid {
                    status,
                    cards,
                    dealt_from,
                    has_more,
                    page_failed,
                    message,
                    message_class: "zite-card-message",
                    ghosts,
                    on_action: dispatch,
                    on_clear: reset_filter,
                    faces: grid.faces(),
                }
            }
            CardGridKeys {
                grid,
                cursor_at: seen,
                on_page_key: move |key: String| match shortcuts::card_key(&key) {
                    _ if status == set_cards::Status::Unknown => {}
                    Some(CardKey::Filter) => filter_open.set(true),
                    Some(CardKey::FilterByName) => open_at_name(filter_open),
                    Some(CardKey::Details | CardKey::Flip) | None => {}
                },
            }
        }
    };

    rsx! {
        // Keyed on the title, which names the set once the catalog lands: a head element
        // takes no new props, so a new name draws a new one.
        PageMeta {
            key: "{tab}",
            title: tab,
            description: "A Magic: The Gathering set's cards in collector number order, to browse and swipe through on Zwipe.",
            path,
        }
        ScreenStyle {}
        DeckPageStyle {}
        // Swiping, the title goes up into the bar at the fold with its `?`, as the web app's header
        // carries it; the page's own heading stays for readers and for wide windows.
        Nav {
            back: swiping.then_some(back),
            title: swiping.then(|| title.clone()).filter(|t| !t.is_empty()),
            title_ghost: unnamed,
            on_hint: swiping.then_some(on_hint),
        }
        main { id: "content", class: "page zite-sets content-enter",
            div { class: if swiping { "zite-screen zite-set-swipe" } else { "zite-screen" },
                if unnamed {
                    SetTitleGhost { on_hint }
                } else {
                    ScreenTitle { title, on_hint }
                }
                {body}
                if !hydrated() {
                    SwipeGhost {}
                    SwipeFailed {}
                }
            }
        }
        // Beside the page, not in it: the page rises as it enters, and a fixed box inside would
        // sit on the page rather than the window until it lands.
        if shows_dock(hydrated(), swiping, status) {
            div { class: "zite-layer",
                div { class: "action-dock action-dock-right zite-set-dock",
                    DockFilter {
                        label: "Filter",
                        dot: filter::shows_dot(&applied),
                        active: !applied.is_empty(),
                        onclick: move |()| filter_open.set(true),
                        on_reset: reset_filter,
                    }
                }
            }
        }
        // Swipe mode fills the window with its dock at the bottom, so it has no footer.
        if !swiping {
            Footer {}
        }
        div { class: "zite-layer",
            if !swiping {
                CardGridHost { grid }
                CardFilterPanel {
                    open: filter_open,
                    filter,
                    config: SheetConfig::default(),
                    on_apply: apply_filter,
                    catalog: cache.0,
                    on_need: move |kinds: &'static [Kind]| cache.ensure(kinds),
                    dictionary: tag_browser,
                    on_toast: move |t: Toast| raise_toast(toast, &t),
                    on_hint: move |()| filter_hint_open.set(true),
                    oracle_tags_info: rsx! {
                        HintButton { topic: HintTopic::FilterOracleTags }
                    },
                    hint: rsx! {
                        if let Some(content) = one_time::content_for(OneTimeHint::Filter) {
                            ContentHintDialog {
                                open: filter_hint_open,
                                content,
                                actions: guide_for_one_time(OneTimeHint::Filter),
                            }
                        }
                    },
                }
            }
            HintHost {}
            ContentHintDialog { open: hint_open, content: set_hint::content() }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tab_waits_for_the_set_s_name() {
        assert_eq!(tab_title("", false), UNNAMED_TITLE, "the served page");
        assert_eq!(tab_title("NEO", true), UNNAMED_TITLE, "no code on the way");
        assert_eq!(
            tab_title("Kamigawa: Neon Dynasty", false),
            "Kamigawa: Neon Dynasty"
        );
    }

    #[test]
    fn the_tab_says_zwipe_until_the_set_s_name_and_the_function_leaves_it_so() {
        assert_eq!(tab_title("", false), "Zwipe");
        let function = include_str!("../../functions/sets/[code].js");
        assert!(!function.contains(r#".on("title""#), "{function}");
        assert!(function.contains("og:title"), "{function}");
    }

    #[test]
    fn a_swipe_link_never_draws_the_grid_s_filter() {
        let loading = set_cards::Status::Loading;
        assert!(
            !shows_dock(false, false, loading),
            "the served page is a swipe link's too"
        );
        assert!(!shows_dock(true, true, loading));
        assert!(shows_dock(true, false, loading));
        assert!(!shows_dock(true, false, set_cards::Status::Unknown));
    }

    #[test]
    fn a_swipe_link_s_mark_is_the_one_the_page_and_its_rules_know() {
        let html = include_str!("../../index.html");
        assert!(html.contains(r#"classList.add("swipe-link", "placed")"#));
        assert!(OPENED_JS.contains("classList.remove('swipe-link')"));
        let css = include_str!("../../assets/style.css");
        assert!(
            css.contains(".swipe-link .zite-screen") && css.contains(".placed .page.zite-sets")
        );
    }

    #[test]
    fn a_swipe_link_keeps_its_heading_s_place_while_a_slow_app_starts() {
        let html = include_str!("../../index.html");
        assert!(!html.contains(r#"classList.remove("swipe-link""#), "{html}");
    }

    #[test]
    fn the_served_page_holds_the_swipe_card_s_ghost_for_a_swipe_link() {
        let mut dom = VirtualDom::new(SwipeGhost);
        dom.rebuild_in_place();
        let ghost = dioxus_ssr::render(&dom);
        assert!(ghost.contains("zite-swipe-ghost"), "{ghost}");
        assert!(ghost.contains("skeleton-image"), "{ghost}");
        let css = include_str!("../../assets/style.css");
        assert!(
            css.contains(".zite-swipe-ghost {\n    display: none;"),
            "a plain set link's page keeps it out"
        );
        assert!(css.contains(".swipe-link .zite-swipe-ghost {\n    display: flex;"));
    }

    #[test]
    fn a_swipe_link_whose_app_can_t_load_says_so_and_offers_retry() {
        let mut dom = VirtualDom::new(SwipeFailed);
        dom.rebuild_in_place();
        let page = dioxus_ssr::render(&dom);
        assert!(page.contains("zite-swipe-failed"), "{page}");
        assert!(page.contains("screen-load-failed"), "{page}");
        let said = set_cards::LOAD_FAILED.replace('\'', "&#39;");
        assert!(page.contains(&said), "{page}");
        assert_eq!(page.matches("<button").count(), 1, "{page}");
        let css = include_str!("../../assets/style.css");
        assert!(css.contains(".zite-swipe-failed {\n    display: none;"));
        assert!(css.contains(".swipe-link.app-failed .zite-swipe-failed {\n    display: flex;"));
        let html = include_str!("../../index.html");
        assert!(html.contains(r#"e.target.closest(".zite-swipe-failed button")"#));
    }

    #[test]
    fn a_set_s_plain_link_whose_app_can_t_load_says_so_in_the_grid_s_place() {
        let css = include_str!("../../assets/style.css");
        assert!(css.contains(
            ".app-failed:not(.swipe-link) .zite-swipe-failed {\n    display: flex;\n    padding-inline: 0;"
        ));
        assert!(css.contains(
            ".app-failed:not(.swipe-link) .zite-screen:has(> .zite-swipe-failed) > :not(.zite-swipe-failed) {\n    display: none;"
        ));
    }

    #[test]
    fn only_a_failed_load_marks_the_app_failed_never_a_wait() {
        let html = include_str!("../../index.html");
        assert_eq!(html.matches(r#"classList.add("app-failed")"#).count(), 1);
        assert!(html.contains(r#"addEventListener("unhandledrejection", failed)"#));
        let timed = html
            .split("setTimeout(")
            .skip(1)
            .filter_map(|rest| rest.split("3000);").next())
            .any(|body| body.contains("failed"));
        assert!(!timed, "a slow load is no failure");
    }
}
