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
//! the name this layout passes; from a root screen the bridge finishes the
//! Activity. On iOS the layout hands over the WKWebView the edge swipe
//! attaches to, and our tao fork delivers the swipe while a list still
//! glides. The web build keeps the browser's own back button.

use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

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
/// goes to what was before.
pub fn replace_deck_entries(navigator: Navigator, deck_id: Uuid, to: Router) {
    if let Some(history) = try_consume_context::<Rc<dyn History>>() {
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
