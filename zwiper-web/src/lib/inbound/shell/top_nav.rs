//! The top nav over every screen, the kit's `NavBar`. On a wide window it is
//! zite's bar, navigation only: the Z mark home and the back square on the
//! left and the screens on the right, the screen's title and `?` at the top
//! of its content. Below the breakpoint ([`NAV_FULL_PX`]) it is the app's
//! header: the back square on every screen but Home and the auth screens,
//! the card search, a section's title with its `?` in the middle, and the
//! hamburger on the right, which opens the kit's menu drawer. The header
//! follows the scroll there (`assets/header_hide.js`).

use components::{
    BackArrow, Decode, HeaderTitle, NavBar, NavFold, ScreenHint, TitleInHeader, use_min_width,
};
use dioxus::prelude::*;
use zwipe_core::domain::logo;

use crate::inbound::app::EscBack;
use crate::inbound::cards::card_search::NavSearch;
use crate::inbound::chrome::leave_guard::LeaveDialog;
use crate::inbound::chrome::media::NAV_FULL_PX;
use crate::inbound::router::Route;
use crate::inbound::shell::deck_opener::DeckOpener;
use crate::inbound::shell::menu_footer::{HelpDialog, MenuFooter};
use crate::inbound::shell::menu_theme::{MenuThemeSheet, ThemeSheetOpen};
use crate::inbound::shell::nav::{self, Back, MenuOpen, Section, label_of, route_of, section_of};

/// The screen on view's title, `?` and back override, which its frame sets.
/// The nav's back square, the header's title and a titled screen's `?`
/// ([`ScreenHint`]) follow it, or the newest overlay's ([`OverlayTitles`]).
#[derive(Clone, PartialEq)]
pub(super) struct PageTitle {
    /// The screen's title.
    pub(super) title: String,
    /// Whether the title names a section, which the folded header shows; a
    /// name (a deck's, a card's) and an overlay's title stay on the page.
    pub(super) section: bool,
    /// Opens the screen's hint, when it has one.
    pub(super) on_hint: Option<Callback<()>>,
    /// What the back arrow does in place of leaving the screen: an overlay
    /// screen under the nav closes itself.
    pub(super) on_back: Option<Callback<()>>,
}

/// Keeps `--web-nav-h` on the root at the nav's height, rounded to whole
/// pixels and grown when its row wraps, for screens that sit under the nav
/// while covering the page.
const NAV_HEIGHT_JS: &str = r"
const nav = document.querySelector('.web-shell > .web-app-nav');
if (window.__zwipeNavHeight) window.__zwipeNavHeight.disconnect();
if (nav) {
    const set = () => document.documentElement.style.setProperty('--web-nav-h', Math.round(nav.getBoundingClientRect().height) + 'px');
    window.__zwipeNavHeight = new ResizeObserver(set);
    window.__zwipeNavHeight.observe(nav);
    set();
}
";

/// Keeps `--scrollbar-w` on the root at the width a screen's scrollbar gutter
/// takes, measured on a hidden scroller inside `.web-main` so it gets the
/// screens' scrollbar styles, and again on every resize (the width changes
/// with zoom, and the narrow layout has none). The nav sits outside the
/// screens' scrollers and is inset by it, so the header ends where the
/// content and footer do.
const SCROLLBAR_WIDTH_JS: &str = r"
const main = document.querySelector('.web-main');
if (window.__zwipeScrollbarW) window.removeEventListener('resize', window.__zwipeScrollbarW);
if (main) {
    const probe = document.createElement('div');
    probe.setAttribute('aria-hidden', 'true');
    probe.style.cssText = 'position:absolute;top:0;left:0;width:100px;height:1px;overflow-y:scroll;scrollbar-gutter:stable;visibility:hidden;pointer-events:none';
    const set = () => {
        main.appendChild(probe);
        document.documentElement.style.setProperty('--scrollbar-w', (probe.offsetWidth - probe.clientWidth) + 'px');
        probe.remove();
    };
    window.__zwipeScrollbarW = set;
    window.addEventListener('resize', set);
    set();
}
";

/// The titles of the overlay screens open under the nav, oldest first: each covers the page, and
/// the newest's back and `?` stand in for the page's own ([`shown_title`]). Kept apart from the
/// page's title, so a page that sets its title late (a deck's name arriving) never takes the back
/// arrow or `?` from an overlay open over it.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct OverlayTitles(pub(super) Signal<Vec<PageTitle>>);

/// While `open`, an overlay screen that covers the page under the nav,
/// known by `title` (which may change while open), takes the screen's `?` (`on_hint`, through
/// [`ScreenHint`]), and the nav's back square calls `on_back`. Closing it
/// gives the page's own back.
pub fn use_overlay_nav(
    open: Signal<bool>,
    title: Memo<String>,
    on_hint: Callback<()>,
    on_back: Callback<()>,
) {
    let titles = try_use_context::<OverlayTitles>();
    // The title this overlay holds in the list, so a new title replaces it in place.
    let mut held = use_signal(|| None::<String>);
    use_effect(move || {
        let Some(OverlayTitles(mut titles)) = titles else {
            return;
        };
        let want = open().then(|| title.read().clone());
        let had = held.peek().clone();
        if want == had {
            return;
        }
        let mut list = titles.write();
        let at = had
            .as_ref()
            .and_then(|old| list.iter().position(|t| &t.title == old));
        match (&want, at) {
            (Some(new), Some(at)) => {
                if let Some(entry) = list.get_mut(at) {
                    entry.title.clone_from(new);
                }
            }
            (Some(new), None) => list.push(PageTitle {
                title: new.clone(),
                section: false,
                on_hint: Some(on_hint),
                on_back: Some(on_back),
            }),
            (None, _) => list.retain(|t| Some(&t.title) != had.as_ref()),
        }
        drop(list);
        held.set(want);
    });
    use_drop(move || {
        if let (Some(OverlayTitles(mut titles)), Some(mine)) = (titles, held.peek().clone()) {
            titles.write().retain(|t| t.title != mine);
        }
    });
}

/// Whose back and `?` are on view: the newest overlay's, else the page's own.
fn shown_title<'a, T>(overlays: &'a [T], page: Option<&'a T>) -> Option<&'a T> {
    overlays.last().or(page)
}

/// The screen's `?` and the back override: [`shown_title`] of the overlays over the page.
pub(super) fn use_shown_title(page: Signal<Option<PageTitle>>) -> Memo<Option<PageTitle>> {
    let overlays = try_use_context::<OverlayTitles>();
    use_memo(move || {
        let held = overlays.map_or_default(|OverlayTitles(t)| t.read().clone());
        let own = page.read().clone();
        shown_title(&held, own.as_ref()).cloned()
    })
}

/// Provides [`TitleInHeader`]: true while the nav is folded into the header,
/// below [`NAV_FULL_PX`], and the header shows the screen's section title.
pub(super) fn use_title_in_header_provider() -> ReadSignal<bool> {
    let full = use_min_width(NAV_FULL_PX);
    let held = use_memo(move || !full());
    use_context_provider(|| TitleInHeader(held.into())).0
}

/// The header's middle: the title of what is on view with its `?`
/// ([`HeaderTitle`]) while the header carries it (`held`) and the title
/// names a section; empty otherwise, a name or an overlay's title staying on
/// its page.
#[component]
fn NavTitle(page: Memo<Option<PageTitle>>, held: ReadSignal<bool>) -> Element {
    let shown = page
        .read()
        .as_ref()
        .filter(|p| p.section && held())
        .map(|p| (p.title.clone(), p.on_hint));
    rsx! {
        if let Some((title, on_hint)) = shown {
            HeaderTitle { title, on_hint }
        }
    }
}

/// Provides the `?` of what is on view, the newest overlay's or the page's,
/// as [`ScreenHint`], for a screen that draws its own `h1`. Called above the
/// screen's outlet, since a context reaches only the caller's descendants.
pub(super) fn use_screen_hint(page: Memo<Option<PageTitle>>) {
    let hint = use_memo(move || page.read().as_ref().and_then(|p| p.on_hint));
    use_context_provider(|| ScreenHint(hint.into()));
}

/// The nav for a signed-in user over the matched screen: the app's menu at
/// every width. A wide window shows Decks, Playstyle, Activity, Commanders,
/// Sets and Guides as pills, the current one lit, then the footer's
/// icons and Log out in the bar, with the mark the way Home. Below the
/// breakpoint the same list folds into the drawer over the footer row.
#[component]
pub fn Shell() -> Element {
    let route: Route = use_route();
    let current = section_of(&route);
    let open = use_menu_open(&route);
    let themes = use_context_provider(|| ThemeSheetOpen(Signal::new(false))).0;
    let own = use_context_provider(|| Signal::new(None::<PageTitle>));
    use_context_provider(|| OverlayTitles(Signal::new(Vec::new())));
    let page = use_shown_title(own);
    use_screen_hint(page);
    let held = use_title_in_header_provider();
    // Help and feedback lives outside the menu, so the menu closes behind it.
    let help = use_signal(|| false);
    use_effect(|| {
        document::eval(NAV_HEIGHT_JS);
        document::eval(SCROLLBAR_WIDTH_JS);
    });

    rsx! {
        div { class: "web-shell",
            // First in the tab order, shown only while focused: moves the focus past the nav.
            a {
                class: "skip-link btn-action",
                href: "#content",
                onclick: move |e: MouseEvent| {
                    e.prevent_default();
                    document::eval(SKIP_TO_CONTENT_JS);
                },
                "Skip to content"
            }
            LeaveDialog {}
            MenuThemeSheet { open: themes }
            HelpDialog { open: help }
            div { class: "web-app-nav",
                NavBar {
                    open,
                    brand: rsx! {
                        NavMark { open }
                        BackButton { back: Back::of(&route), page, open }
                        NavSearch {}
                    },
                    persistent: rsx! {
                        NavTitle { page, held }
                    },
                    links: rsx! {
                        for section in Section::LISTED {
                            li { key: "{label_of(section)}",
                                NavLink { to: route_of(section), label: label_of(section), current: current == Some(section), open }
                            }
                        }
                        li {
                            NavLink { to: Route::Guides {}, label: GUIDES, current: is_guides(&route), open }
                        }
                    },
                    trailing: rsx! {
                        MenuFooter { open, help, signed_in: true }
                    },
                    fold: NavFold::Drawer,
                }
            }
            main { class: "web-main", id: "content", tabindex: "-1",
                Outlet::<Route> {}
            }
        }
    }
}

/// Puts the focus at the top of the page's content, so the next Tab goes to its first control.
pub(super) const SKIP_TO_CONTENT_JS: &str =
    "document.getElementById('content')?.focus({ preventScroll: true });";

/// The nav entry for the guides, which every visitor can read.
const GUIDES: &str = "Guides";

/// Whether `route` is the guides or one guide, where the Guides entry lights.
const fn is_guides(route: &Route) -> bool {
    matches!(route, Route::Guides {} | Route::GuidePage { .. })
}

/// The signed-out menu: `Sets`, `Guides` and `Log in`, the one account
/// link. Create account and Forgot password are links on the Log in screen,
/// not places in the nav.
fn public_links() -> [(Route, &'static str); 3] {
    [
        (route_of(Section::Sets), label_of(Section::Sets)),
        (Route::Guides {}, GUIDES),
        (Route::Login {}, "Log in"),
    ]
}

/// The nav over the public screens: the mark, then the signed-out menu
/// ([`public_links`]), the current one lit, and the footer's `!`, About icon
/// and theme pair, in the bar on a wide window and at the drawer's foot
/// below the breakpoint.
#[component]
pub fn PublicNav() -> Element {
    let route: Route = use_route();
    let open = use_menu_open(&route);
    let themes = use_context_provider(|| ThemeSheetOpen(Signal::new(false))).0;
    let own: Signal<Option<PageTitle>> = use_context();
    let page = use_shown_title(own);
    let TitleInHeader(held) = use_context();
    let help = use_signal(|| false);
    // Each link with whether it is lit: its own page, a guide under Guides,
    // a set under Sets.
    let links = public_links().map(|(to, label)| {
        let lit = to == route
            || (label == GUIDES && is_guides(&route))
            || (to == route_of(Section::Sets) && section_of(&route) == Some(Section::Sets));
        (to, label, lit)
    });
    rsx! {
        div { class: "web-app-nav",
            NavBar {
                open,
                brand: rsx! {
                    NavMark { open }
                    BackButton { back: Back::of(&route), page, open }
                    NavSearch {}
                },
                persistent: rsx! {
                    NavTitle { page, held }
                },
                links: rsx! {
                    for (to, label, lit) in links {
                        li { key: "{label}",
                            NavLink { current: lit, to, label, open }
                        }
                    }
                },
                trailing: rsx! {
                    MenuFooter { open, help, signed_in: false }
                },
                fold: NavFold::Drawer,
            }
        }
        MenuThemeSheet { open: themes }
        HelpDialog { open: help }
    }
}

/// The root's menu state. A new route closes the menu: the state outlives
/// the screen, so the kit's close transition plays over the new one. The
/// drawer's sheet registers itself on the overlay stack, so Escape and the
/// browser's back close it instead of leaving the screen.
fn use_menu_open(route: &Route) -> Signal<bool> {
    let route = route.clone();
    let mut open = use_context::<MenuOpen>().0;
    use_effect(use_reactive!(|route| {
        let _ = route;
        open.set(false);
    }));
    open
}

/// One nav entry, lit when it is `current`. A plain anchor, so the lit row
/// stays lit on the section's sub pages, where the router's `Link` would
/// clear `aria-current`. A tap closes the menu and, off the screen it opens,
/// a sub page included, navigates there. A modified click is left to the
/// browser, for a new tab or window.
#[component]
fn NavLink(to: Route, label: &'static str, current: bool, mut open: Signal<bool>) -> Element {
    rsx! {
        a {
            href: "{to}",
            class: if current { "active" } else { "" },
            "aria-current": current.then_some("page"),
            onclick: move |evt: MouseEvent| {
                if evt.modifiers().intersects(Modifiers::CONTROL | Modifiers::META | Modifiers::SHIFT | Modifiers::ALT) {
                    return;
                }
                evt.prevent_default();
                open.set(false);
                if router().full_route_string() != to.to_string() {
                    navigator().push(to.clone());
                }
            },
            "{label}"
        }
    }
}

/// The Z mark, the app icon's art, in the logo color, linking Home (Login
/// when signed out, through the auth gate). A wide window's brand, with
/// the back arrow beside it; below the breakpoint the corner holds the
/// arrow alone.
#[component]
fn NavMark(open: Signal<bool>) -> Element {
    rsx! {
        Link {
            to: Route::Home {},
            class: "nav-brand web-nav-mark web-nav-wide",
            "aria-label": "Home",
            onclick: move |_| open.set(false),
            NavLogo {}
        }
    }
}

/// The Z mark's art, as zite draws it: it decodes when the nav mounts and
/// shimmers while the pointer is over it.
#[component]
fn NavLogo() -> Element {
    let mut hovering = use_signal(|| false);
    rsx! {
        span {
            class: "nav-logo",
            "aria-hidden": "true",
            onmouseenter: move |_| hovering.set(true),
            onmouseleave: move |_| hovering.set(false),
            Decode { text: logo::Z, hover: hovering }
        }
    }
}

/// Whether Esc with nothing open goes back on `route`: on the screens a deck's
/// `a`, `r` and `e` open (Add, Remove and Edit), back to the deck, and in the
/// search results' and a set's swipe mode, back to the grid. Nowhere else.
fn esc_goes_back(route: &Route) -> bool {
    matches!(
        route,
        Route::AddDeckCard { .. }
            | Route::RemoveDeckCard { .. }
            | Route::EditDeck { .. }
            | Route::Search { swipe: Some(_), .. }
            | Route::SetCards { swipe: Some(_), .. }
    )
}

/// The back arrow in the left corner below the breakpoint, boxed like the
/// hamburger, on every screen but Home and the auth screens, which hold its
/// slot empty. It goes to the screen's fixed parent, or the screen before
/// this one, or Home when the tab has no history. On a deck's Add, Remove and
/// Edit, and in the search results' and a set's swipe mode, Esc with nothing open does the same ([`EscBack`], [`esc_goes_back`]).
///
/// While an overlay screen sits under the nav (see [`use_overlay_nav`]),
/// the arrow closes it instead.
#[component]
fn BackButton(
    back: Option<Back>,
    page: Memo<Option<PageTitle>>,
    mut open: Signal<bool>,
) -> Element {
    let navigator = use_navigator();
    let opener: DeckOpener = use_context();
    let on_back = page.read().as_ref().and_then(|p| p.on_back);
    let has_back = on_back.is_some() || back.is_some();
    let route: Route = use_route();
    let esc = has_back && esc_goes_back(&route);
    let go_back = use_callback(move |()| {
        open.set(false);
        if let Some(close) = on_back {
            close.call(());
            return;
        }
        let Some(back) = &back else {
            return;
        };
        let parent = match back {
            Back::To(route) => route.clone(),
            Back::Opener(deck_id) => opener.back_from(*deck_id),
            Back::Previous => Route::Home {},
        };
        nav::back_or(navigator, parent);
    });
    let esc_back = try_use_context::<EscBack>();
    use_effect(use_reactive!(|esc| {
        if let Some(EscBack(mut slot)) = esc_back {
            slot.set(esc.then_some(go_back));
        }
    }));
    use_drop(move || {
        if let Some(EscBack(mut slot)) = esc_back {
            slot.set(None);
        }
    });
    if !has_back {
        // A screen with no back keeps the box's slot, so the bar holds still
        // between Home and the screens below it.
        return rsx! {
            span { class: "nav-brand app-nav-back nav-back-held", "aria-hidden": "true" }
        };
    }
    rsx! {
        BackArrow { onclick: move |()| go_back.call(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_z_mark_decodes_like_zite_s_and_hides_from_screen_readers() {
        let mut dom = VirtualDom::new(NavLogo);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(
            html.contains("class=\"nav-logo\"") && html.contains("aria-hidden=\"true\""),
            "the art is hidden from screen readers, the link's label names it: {html}"
        );
        let art = html
            .split_once('>')
            .and_then(|(_, rest)| rest.split_once("</span>"))
            .map(|(art, _)| art);
        assert!(
            art.is_some_and(|art| !art.is_empty() && art.chars().all(char::is_whitespace)),
            "the art starts blank, its size kept, for the decode to draw it: {html}"
        );
    }

    #[test]
    fn the_signed_in_menu_lists_sets_and_a_set_s_page_lights_it() {
        let labels: Vec<&str> = Section::LISTED.into_iter().map(label_of).collect();
        assert_eq!(
            labels,
            ["Decks", "Playstyle", "Activity", "Commanders", "Sets"],
            "the signed-in menu's entries before Guides"
        );
        assert_eq!(
            section_of(&Route::SetCards {
                code: "otj".to_owned(),
                swipe: None
            }),
            Some(Section::Sets),
            "a set's page lights Sets"
        );
    }

    #[test]
    fn an_entry_is_lit_by_its_section_not_by_the_router() {
        #[derive(Props, Clone, Copy, PartialEq)]
        struct Lit {
            current: bool,
        }
        fn entry(lit: Lit) -> Element {
            let open = use_signal(|| true);
            rsx! { NavLink { to: Route::Guides {}, label: GUIDES, current: lit.current, open } }
        }
        let render = |current| {
            let mut dom = VirtualDom::new_with_props(entry, Lit { current });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let lit = render(true);
        assert!(
            lit.contains("href=\"/guides\"") && lit.contains("aria-current=\"page\""),
            "a lit entry links its section and is marked the current page whatever route is on view: {lit}"
        );
        let dark = render(false);
        assert!(!dark.contains("aria-current"), "{dark}");
    }

    #[test]
    fn the_signed_out_menu_is_sets_guides_and_log_in() {
        let labels: Vec<&str> = public_links().iter().map(|(_, label)| *label).collect();
        assert_eq!(labels, ["Sets", "Guides", "Log in"]);
        assert!(
            !public_links()
                .iter()
                .any(|(to, _)| matches!(to, Route::ForgotPassword {} | Route::Register {})),
            "Create account and Forgot password live on the Log in screen"
        );
    }

    #[test]
    fn an_overlay_s_title_shows_over_the_page_s_whenever_the_page_sets_its_own() {
        let page = "Goblin Horde";
        assert_eq!(shown_title(&["Cards"], Some(&page)), Some(&"Cards"));
        assert_eq!(
            shown_title(&["Cards", "Swipe select"], Some(&page)),
            Some(&"Swipe select"),
            "the newest overlay"
        );
        assert_eq!(shown_title::<&str>(&[], Some(&page)), Some(&"Goblin Horde"));
        assert_eq!(shown_title::<&str>(&[], None), None);
    }

    #[test]
    fn esc_goes_back_from_a_deck_s_add_remove_and_edit_and_swipe_modes_alone() {
        let d = uuid::Uuid::from_u128(1);
        for route in [
            Route::AddDeckCard { deck_id: d },
            Route::RemoveDeckCard { deck_id: d },
            Route::EditDeck { deck_id: d },
            Route::Search {
                q: "bolt".to_owned(),
                swipe: Some("1".to_owned()),
            },
            Route::SetCards {
                code: "frc".to_owned(),
                swipe: Some("1".to_owned()),
            },
        ] {
            assert!(esc_goes_back(&route), "{route:?}");
        }
        for route in [
            Route::ViewDeck {
                deck_id: d,
                view: None,
            },
            Route::DeckList {},
            Route::Config {},
            Route::Commanders {},
            Route::Home {},
        ] {
            assert!(!esc_goes_back(&route), "{route:?}");
        }
    }
}
