//! Edge back-swipe and hardware-back navigation.
//!
//! zwiper on mobile is native Rust driving a WebView, and the router runs on
//! an in-memory history stack, so the OS back intent (iOS left-edge swipe,
//! Android hardware or gesture back) does not reach it on its own. This layout
//! wraps every route and bridges that intent through orangui's `use_os_back`,
//! which closes the top open overlay first and otherwise calls the router's
//! `go_back`.
//!
//! On Android the generated `MainActivity` is patched post-bundle
//! (`zcripts/android/back_handler.sh`) to dispatch a `zwipe:back` DOM event,
//! the name this layout passes; from a root screen the bridge opens the home
//! screen, and the app stays in Recents. On iOS the layout hands over the
//! WKWebView the edge swipe attaches to, and our tao fork delivers the swipe
//! while a list still glides. The web build keeps the browser's own back
//! button.

use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::str::FromStr;

use dioxus::history::History;
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::ZwipeClient;

use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::navigation::leave_guard::LeaveDialog;
use crate::inbound::components::send_to::{SendToHost, use_send_to};
use crate::inbound::router::Router;

/// Layout wrapping all routes: installs the OS-back bridge, then renders the
/// active route via `Outlet`, with the leave guard's dialog over it. Being a
/// layout puts it inside the router context, so `use_navigator()` resolves
/// here.
#[component]
pub fn BackHandlerLayout() -> Element {
    let nav = use_navigator();
    let go_back = use_callback(move |()| {
        let can = nav.can_go_back();
        if can {
            nav.go_back();
        }
        can
    });
    components::use_os_back("zwipe:back", webview, go_back);
    use_set_chips(nav);
    // Send to serves the signed-out card pages too, which ask for a login before it opens.
    let send_to = use_send_to();

    rsx! {
        Outlet::<Router> {}
        SendToHost { send_to }
        LeaveDialog {}
    }
}

/// Provides the set chips to every screen: the app's catalog for the symbols, and a tap opening
/// the set's page.
fn use_set_chips(nav: Navigator) {
    let cache: CatalogCache = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let open = use_callback(move |code: String| {
        nav.push(Router::SetCards { code, swipe: None });
    });
    use_hook(move || cache.ensure_set_catalog(client));
    use_context_provider(|| components::SetChips {
        catalog: cache.0,
        open,
    });
}

/// A screen's Back to `parent`: the screen before this one when there is
/// one, else `parent` in this screen's place. Back never pushes, so the OS
/// back after it cannot return through the screen it left.
pub fn back_or(navigator: Navigator, parent: Router) {
    if navigator.can_go_back() {
        navigator.go_back();
    } else {
        navigator.replace(parent);
    }
}

/// Shows `to` in place of every entry the deck `deck_id` holds at the top of the history, so one
/// Back from `to` lands on the screen before the deck was opened. The deck's Profile sits on its
/// Cards, so a replace of the top entry alone would leave the source deck under the copy. When
/// the entry before the deck's is already `to` (a deck opened from Decks, then deleted), the move
/// lands on that entry instead of replacing onto a second copy of it, so one Back from there still
/// goes to what was before. With another screen on view, one over the deck such as Edit deck
/// included, the reader has moved on and nothing moves.
pub fn replace_deck_entries(navigator: Navigator, deck_id: Uuid, to: Router) {
    if let Some(history) = try_consume_context::<Rc<dyn History>>() {
        if !is_deck_page(&history.current_route(), deck_id) {
            return;
        }
        let deck = deck_id.to_string();
        let target = to.to_string();
        while navigator.can_go_back() {
            let here = history.current_route();
            navigator.go_back();
            let there = history.current_route();
            if there == here {
                // A guard held the move.
                break;
            }
            if !there.contains(&deck) {
                if there == target {
                    // Already the screen the move shows: stand on it.
                    return;
                }
                // One entry too far: the deck's lowest entry is the one to replace.
                navigator.go_forward();
                break;
            }
        }
    }
    navigator.replace(to);
}

/// Whether `path` is the page of the deck `deck_id`, its Profile or the Cards over it.
fn is_deck_page(path: &str, deck_id: Uuid) -> bool {
    matches!(
        Router::from_str(path),
        Ok(Router::ViewDeck { deck_id: on_view, .. }) if on_view == deck_id
    )
}

/// Shows the screen a sign-in lands on, with no signed-out form left behind it for Back to reach.
/// With nothing in `asked_by` that is Home, alone in the history, so Back there leaves the app.
/// A sign-in another screen asked for stands on that screen again, over what was under it.
pub fn land_signed_in(navigator: Navigator, asked_by: Option<Router>) {
    if let Some(history) = try_consume_context::<Rc<dyn History>>() {
        drop_signed_out_forms(&*history, asked_by.as_ref());
    }
    // The router repaints on its own moves only.
    navigator.replace(asked_by.unwrap_or(Router::Home {}));
}

/// Rewrites `history` for a sign-in. With no `asked_by` it holds one entry. Otherwise the entries
/// that aren't signed-out forms stay in order and `asked_by` is on top, once; a form at the very
/// bottom, where the app opened signed out, gives its place to Home.
fn drop_signed_out_forms(history: &dyn History, asked_by: Option<&Router>) {
    let mut entries = vec![history.current_route()];
    while history.can_go_back() {
        history.go_back();
        entries.push(history.current_route());
    }
    let Some(asked_by) = asked_by else {
        return;
    };
    let opened_on_form = entries
        .last()
        .is_some_and(|entry| is_signed_out_form(entry));
    let home = opened_on_form.then(|| Router::Home {}.to_string());
    let kept = entries
        .into_iter()
        .rev()
        .filter(|entry| !is_signed_out_form(entry));
    let mut kept = home.into_iter().chain(kept).chain([asked_by.to_string()]);
    if let Some(bottom) = kept.next() {
        history.replace(bottom);
    }
    // The history skips a push of the entry it is already on.
    for entry in kept {
        history.push(entry);
    }
}

/// Whether the history entry `path` is Log in, Create account or Forgot password.
fn is_signed_out_form(path: &str) -> bool {
    matches!(
        Router::from_str(path),
        Ok(Router::Login {} | Router::Register {} | Router::ForgotPassword {})
    )
}

/// The app's `WKWebView`, for the edge-swipe recognizer and the killed-page
/// overlay.
#[cfg(all(target_os = "ios", feature = "mobile"))]
pub fn webview() -> Option<NonNull<c_void>> {
    use dioxus::mobile::wry::WebViewExtIOS;
    let webview = dioxus::mobile::window().webview.webview();
    NonNull::new((&raw const *webview).cast_mut().cast())
}

/// No `WKWebView` off iOS.
#[cfg(not(all(target_os = "ios", feature = "mobile")))]
pub fn webview() -> Option<NonNull<c_void>> {
    None
}

#[cfg(test)]
mod tests {
    use dioxus::history::MemoryHistory;

    use super::*;

    /// A history opened on the first of `paths` and moved through the rest.
    fn history_of(paths: &[&str]) -> MemoryHistory {
        let (first, rest) = paths.split_first().unwrap();
        let history = MemoryHistory::with_initial_path(first);
        for path in rest {
            history.push((*path).to_owned());
        }
        history
    }

    /// Every entry from the one on view down, as Back meets them.
    fn back_through(history: &MemoryHistory) -> Vec<String> {
        let mut seen = vec![history.current_route()];
        while history.can_go_back() {
            history.go_back();
            seen.push(history.current_route());
        }
        seen
    }

    #[test]
    fn a_sign_in_onto_home_leaves_one_entry() {
        for paths in [
            &["/login"][..],
            &["/login", "/register", "/login"],
            &["/login", "/forgot-password", "/login"],
            &["/", "/deck", "/login"],
            &["/login", "/about", "/login"],
        ] {
            let history = history_of(paths);
            drop_signed_out_forms(&history, None);
            assert!(!history.can_go_back(), "{paths:?}");
        }
    }

    #[test]
    fn a_sign_in_a_screen_asked_for_returns_to_it_over_what_was_under_it() {
        let set = Router::SetCards {
            code: "dom".to_owned(),
            swipe: Some("1".to_owned()),
        };
        let path = set.to_string();
        // Opened signed out, then Sets, a set, and its Send to by way of Create account.
        let history = history_of(&["/login", "/sets", &path, "/register", "/login"]);
        drop_signed_out_forms(&history, Some(&set));
        assert_eq!(back_through(&history), [path.as_str(), "/sets", "/"]);

        // Logged out from Decks first, so the form isn't the bottom entry.
        let history = history_of(&["/", "/login", "/sets", &path, "/login"]);
        drop_signed_out_forms(&history, Some(&set));
        assert_eq!(back_through(&history), [path.as_str(), "/sets", "/"]);

        // The menu took the reader somewhere else before the sign-in.
        let history = history_of(&["/login", &path, "/about", "/login"]);
        drop_signed_out_forms(&history, Some(&set));
        assert_eq!(
            back_through(&history),
            [path.as_str(), "/about", path.as_str(), "/"]
        );
    }

    /// Log in under the router, with a button standing in for a sign-in that lands on Home.
    #[test]
    fn back_after_a_sign_in_has_no_log_in_to_show() {
        #[derive(Debug, Clone, PartialEq, Routable)]
        #[rustfmt::skip]
        enum Route {
            #[route("/login")]
            Login {},
            #[route("/")]
            Home {},
        }
        #[component]
        fn Login() -> Element {
            let navigator = use_navigator();
            use_effect(move || land_signed_in(navigator, None));
            rsx! { "Log in" }
        }
        #[component]
        fn Home() -> Element {
            rsx! { "Home" }
        }
        let history: Rc<dyn History> = Rc::new(history_of(&["/", "/login"]));
        let mut dom = VirtualDom::new(|| rsx! { Router::<Route> {} });
        dom.provide_root_context(Rc::clone(&history));
        dom.rebuild_in_place();
        for _ in 0..8 {
            dom.process_events();
            dom.render_immediate_to_vec();
        }
        assert_eq!(history.current_route(), "/");
        assert!(!history.can_go_back(), "Home is the first screen");
    }

    /// A clone that lands on the page each history ends on.
    #[test]
    fn a_clone_replaces_its_deck_only_while_the_deck_is_on_view() {
        const SOURCE: Uuid = Uuid::from_u128(1);
        const CLONE: Uuid = Uuid::from_u128(2);
        #[derive(Debug, Clone, PartialEq, Routable)]
        #[rustfmt::skip]
        enum Route {
            #[route("/deck")]
            Decks {},
            #[route("/deck/get/:deck_id")]
            Deck { deck_id: Uuid },
            #[route("/deck/update/:deck_id")]
            Edit { deck_id: Uuid },
        }
        fn use_clone_landing() {
            let navigator = use_navigator();
            use_effect(move || {
                let clone = Router::ViewDeck {
                    deck_id: CLONE,
                    view: None,
                };
                replace_deck_entries(navigator, SOURCE, clone);
            });
        }
        #[component]
        fn Decks() -> Element {
            use_clone_landing();
            rsx! { "Decks" }
        }
        #[component]
        fn Deck(deck_id: Uuid) -> Element {
            use_clone_landing();
            rsx! { "{deck_id}" }
        }
        #[component]
        fn Edit(deck_id: Uuid) -> Element {
            use_clone_landing();
            rsx! { "{deck_id}" }
        }
        let source = format!("/deck/get/{SOURCE}");
        let clone = format!("/deck/get/{CLONE}");
        let edit = format!("/deck/update/{SOURCE}");
        for (paths, expected) in [
            (&["/deck", &source][..], &clone),
            (&["/deck", &source, "/deck"], &"/deck".to_owned()),
            (&["/deck", &source, &edit], &edit),
        ] {
            let history: Rc<dyn History> = Rc::new(history_of(paths));
            let mut dom = VirtualDom::new(|| rsx! { Router::<Route> {} });
            dom.provide_root_context(Rc::clone(&history));
            dom.rebuild_in_place();
            for _ in 0..8 {
                dom.process_events();
                dom.render_immediate_to_vec();
            }
            let here = history.current_route();
            assert_eq!(here.split('?').next(), Some(expected.as_str()), "{paths:?}");
        }
    }
}
