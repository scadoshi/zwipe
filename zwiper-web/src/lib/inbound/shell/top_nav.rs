//! The top nav over every screen, the kit's `NavBar`. On a wide window it is
//! zite's bar: the Z mark home on the left and the screens and `Community`
//! on the right. Below the breakpoint it is the app's header: a back arrow
//! on the left on every screen but Home and the auth screens, the screen's
//! title and its `?` in the middle, and the hamburger on the right, with the
//! menu dropping from it. The header follows the scroll there
//! (`assets/header_hide.js`).

use components::{BackArrow, Decode, InfoButton, NavBar, use_overlay_back};
use dioxus::prelude::*;
use zwipe_core::domain::logo;

use crate::inbound::app::EscBack;
use crate::inbound::cards::card_search::NavSearch;
use crate::inbound::chrome::leave_guard::LeaveDialog;
use crate::inbound::router::Route;
use crate::inbound::shell::deck_opener::DeckOpener;
use crate::inbound::shell::menu_footer::MenuFooter;
use crate::inbound::shell::nav::{self, Back, MenuOpen, Section, label_of, route_of, section_of};

/// The screen on view's title and its `?`, which the folded nav shows
/// between the corners and a wide window's nav shows in its icon row. The
/// screen's frame sets it.
#[derive(Clone, PartialEq)]
pub(super) struct PageTitle {
    /// The screen's title.
    pub(super) title: String,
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

/// The titles of the overlay screens that hold the nav, oldest first: each covers the page under
/// the nav, and the newest shows in place of the page's own ([`shown_title`]). Kept apart from the
/// page's title, so a page that sets its title late (a deck's name arriving) never takes the nav
/// from an overlay open over it.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct OverlayTitles(pub(super) Signal<Vec<PageTitle>>);

/// While `open`, an overlay screen that covers the page under the nav
/// takes the nav's title and `?` (`title`, `on_hint`), and its back arrow
/// calls `on_back`. Closing it gives the page's own back.
pub fn use_overlay_nav(
    open: Signal<bool>,
    title: String,
    on_hint: Callback<()>,
    on_back: Callback<()>,
) {
    let titles = try_use_context::<OverlayTitles>();
    let mine = title.clone();
    use_effect(move || {
        let Some(OverlayTitles(mut titles)) = titles else {
            return;
        };
        let held = titles.peek().iter().any(|t| t.title == title);
        if open() && !held {
            titles.write().push(PageTitle {
                title: title.clone(),
                on_hint: Some(on_hint),
                on_back: Some(on_back),
            });
        } else if !open() && held {
            titles.write().retain(|t| t.title != title);
        }
    });
    use_drop(move || {
        if let Some(OverlayTitles(mut titles)) = titles {
            titles.write().retain(|t| t.title != mine);
        }
    });
}

/// What the nav shows: the newest overlay's title, else the page's own.
fn shown_title<'a, T>(overlays: &'a [T], page: Option<&'a T>) -> Option<&'a T> {
    overlays.last().or(page)
}

/// The nav's title, `?` and back override: [`shown_title`] of the overlays over the page.
fn use_shown_title(page: Signal<Option<PageTitle>>) -> Memo<Option<PageTitle>> {
    let overlays = try_use_context::<OverlayTitles>();
    use_memo(move || {
        let held = overlays.map_or_default(|OverlayTitles(t)| t.read().clone());
        let own = page.read().clone();
        shown_title(&held, own.as_ref()).cloned()
    })
}

/// The `?` a wide window's nav carries for the screen on view, if any.
fn nav_hint(page: Memo<Option<PageTitle>>) -> Option<Callback<()>> {
    page.read().as_ref().and_then(|p| p.on_hint)
}

/// The nav for a signed-in user over the matched screen: the app's menu at
/// every width. A wide window shows Decks, Playstyle, Activity, Commanders,
/// Sets and Guides as pills, the current one lit, then the footer's
/// icons, the screen's `?` and Log out in the bar, with the mark the way
/// Home. Below the
/// breakpoint the same list folds behind the hamburger over the footer row.
#[component]
pub fn Shell() -> Element {
    let route: Route = use_route();
    let current = section_of(&route);
    let open = use_menu_open(&route);
    let own = use_context_provider(|| Signal::new(None::<PageTitle>));
    use_context_provider(|| OverlayTitles(Signal::new(Vec::new())));
    let page = use_shown_title(own);
    use_effect(|| {
        document::eval(NAV_HEIGHT_JS);
    });

    rsx! {
        div { class: "web-shell",
            LeaveDialog {}
            div { class: "web-app-nav",
                NavBar {
                    open,
                    brand: rsx! {
                        NavMark { open }
                        BackButton { back: Back::of(&route), page, open }
                        NavSearch {}
                    },
                    persistent: rsx! {
                        NavTitle { page }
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
                        MenuFooter { open, signed_in: true, hint: nav_hint(page) }
                    },
                }
            }
            main { class: "web-main",
                Outlet::<Route> {}
            }
        }
    }
}

/// The nav entry for the guides, which every visitor can read.
const GUIDES: &str = "Guides";

/// Whether `route` is the guides or one guide, where the Guides entry lights.
const fn is_guides(route: &Route) -> bool {
    matches!(route, Route::Guides {} | Route::GuidePage { .. })
}

/// The signed-out menu: `Sets`, `Guides`, `Log in` and `Create account`.
/// Forgot password is a link on the Log in screen, not a place in the nav.
fn public_links() -> [(Route, &'static str); 4] {
    [
        (route_of(Section::Sets), label_of(Section::Sets)),
        (Route::Guides {}, GUIDES),
        (Route::Login {}, "Log in"),
        (Route::Register {}, "Create account"),
    ]
}

/// The nav over the public screens: the mark, then the signed-out menu
/// ([`public_links`]), the current one lit, and the footer's `!`, About icon
/// and theme pair, in the bar on a wide window and under the folded list
/// below the breakpoint.
#[component]
pub fn PublicNav() -> Element {
    let route: Route = use_route();
    let open = use_menu_open(&route);
    let own: Signal<Option<PageTitle>> = use_context();
    let page = use_shown_title(own);
    let links = public_links();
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
                    NavTitle { page }
                },
                links: rsx! {
                    for (to, label) in links {
                        li { key: "{label}",
                            NavLink { current: to == route || (label == GUIDES && is_guides(&route)) || (to == route_of(Section::Sets) && section_of(&route) == Some(Section::Sets)), to, label, open }
                        }
                    }
                },
                trailing: rsx! {
                    MenuFooter { open, signed_in: false, hint: nav_hint(page) }
                },
            }
        }
    }
}

/// The root's menu state. A new route closes the menu: the state outlives
/// the screen, so the kit's close transition plays over the new one. While
/// the menu is open, Escape and the browser's back close it instead of
/// leaving the screen.
fn use_menu_open(route: &Route) -> Signal<bool> {
    let route = route.clone();
    let mut open = use_context::<MenuOpen>().0;
    use_overlay_back(open);
    use_effect(use_reactive!(|route| {
        let _ = route;
        open.set(false);
    }));
    open
}

/// One nav entry, lit when it is `current`. A tap navigates and leaves the
/// menu to the next screen to close; on the screen it opens, it closes the
/// menu instead.
#[component]
fn NavLink(to: Route, label: &'static str, current: bool, mut open: Signal<bool>) -> Element {
    rsx! {
        Link {
            to,
            class: if current { "active" } else { "" },
            onclick: move |_| {
                if current {
                    open.set(false);
                }
            },
            "{label}"
        }
    }
}

/// The screen's title and `?`, in the middle of the folded nav.
#[component]
fn NavTitle(page: Memo<Option<PageTitle>>) -> Element {
    let Some(PageTitle { title, on_hint, .. }) = page() else {
        return rsx! {};
    };
    rsx! {
        div { class: "app-nav-title",
            h2 { class: "app-nav-title-text", "{title}" }
            if let Some(open) = on_hint {
                InfoButton { onclick: move |_| open.call(()) }
            }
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
/// `a`, `r` and `e` open (Add, Remove and Edit), back to the deck, and nowhere
/// else.
fn esc_goes_back(route: &Route) -> bool {
    matches!(
        route,
        Route::AddDeckCard { .. } | Route::RemoveDeckCard { .. } | Route::EditDeck { .. }
    )
}

/// The back arrow in the left corner below the breakpoint, boxed like the
/// hamburger, on every screen but Home and the auth screens, which hold its
/// slot empty. It goes to the screen's fixed parent, or the screen before
/// this one, or Home when the tab has no history. On a deck's Add, Remove and
/// Edit, Esc with nothing open does the same ([`EscBack`], [`esc_goes_back`]).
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
    fn the_header_has_no_sets_button_and_the_menu_lists_sets() {
        let src = include_str!("top_nav.rs");
        let css = include_str!("../../../../assets/web.css");
        let brands: Vec<&str> = src
            .split(concat!("brand", ": rsx! {"))
            .skip(1)
            .filter_map(|rest| {
                rest.split_once(concat!("persistent", ":"))
                    .map(|(brand, _)| brand)
            })
            .collect();
        assert_eq!(brands.len(), 2, "the signed-in and signed-out navs");
        for brand in brands {
            assert!(
                !brand.contains("Sets"),
                "the header holds no Sets button: {brand}"
            );
        }
        assert!(
            !css.contains("nav-sets"),
            "no rules for a header Sets button"
        );
        assert!(
            Section::LISTED.contains(&Section::Sets),
            "the signed-in menu lists Sets"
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
    fn the_signed_out_menu_is_sets_guides_log_in_and_create_account() {
        let labels: Vec<&str> = public_links().iter().map(|(_, label)| *label).collect();
        assert_eq!(labels, ["Sets", "Guides", "Log in", "Create account"]);
        assert!(
            !public_links()
                .iter()
                .any(|(to, _)| *to == Route::ForgotPassword {}),
            "Forgot password lives on the Log in screen"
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
    fn esc_goes_back_from_a_deck_s_add_remove_and_edit_alone() {
        let d = uuid::Uuid::from_u128(1);
        for route in [
            Route::AddDeckCard { deck_id: d },
            Route::RemoveDeckCard { deck_id: d },
            Route::EditDeck { deck_id: d },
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
            Route::CommanderMaybeboard {},
            Route::Home {},
        ] {
            assert!(!esc_goes_back(&route), "{route:?}");
        }
    }
}
