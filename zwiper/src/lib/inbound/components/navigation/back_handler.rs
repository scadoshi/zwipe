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

use components::use_toast;
use dioxus::prelude::*;
use dioxus::router::Navigator;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_ui::deck::create_gate;

use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::navigation::leave_guard::LeaveDialog;
use crate::inbound::components::navigation::return_to;
use crate::inbound::components::send_to::{SendToHost, use_send_to};
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::inbound::screens::deck::create::CreateDeckCommanderSeed;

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
    use_create_deck_from(nav);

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

/// Provides Create deck to every card's details: a session's create gate, then the Create deck
/// form with the card in the commander slot; Login signed out, coming back to the screen it was
/// pressed on.
fn use_create_deck_from(nav: Navigator) {
    let router = dioxus::router::try_router();
    let session: Signal<Option<Session>> = use_context();
    let seed: CreateDeckCommanderSeed = use_context();
    let toasts = use_toast();
    let create = use_callback(move |card: Card| {
        let Some(verified) = session
            .peek()
            .as_ref()
            .filter(|s| !s.is_expired())
            .map(|s| s.user.email_verified_at.is_some())
        else {
            if let Some(router) = router {
                return_to::remember(router.current::<Router>());
            }
            nav.push(Router::Login {});
            return;
        };
        match create_gate(verified, 0) {
            Ok(()) => {
                let mut slot = seed.0;
                slot.set(Some(card));
                nav.push(Router::CreateDeck);
            }
            Err(warning) => ui_toast::raise(toasts, warning),
        }
    });
    use_context_provider(|| components::CreateDeckFrom(create));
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
