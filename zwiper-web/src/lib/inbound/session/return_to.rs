//! Where a signed-out visit was headed, kept for the sign-in that follows.
//!
//! [`AuthGate`](super::auth_gate::AuthGate) saves the route it turned away in
//! the tab's `sessionStorage`, and a shared deck saves its own for a signed-out
//! reader; Login's sign-in takes it back and goes there instead of Home. What comes back out is parsed into a [`Route`] again, so
//! only a path on this origin that needs a session is ever followed.

use std::str::FromStr;

use zwipe_ui::screens::card_lookup::Ask;

#[cfg(target_arch = "wasm32")]
use crate::inbound::chrome::trail;
use crate::inbound::router::Route;

/// The `sessionStorage` key the path lives under.
#[cfg_attr(
    not(target_arch = "wasm32"),
    expect(dead_code, reason = "read and written only in the browser build")
)]
const RETURN_TO_KEY: &str = "zwiper-web.return-to";

/// `path` as a route to return to after sign-in: a same-origin path (one
/// leading `/`, no backslash) that parses to a route behind the sign-in.
/// Home, the signed-out screens, the open pages and unknown paths give
/// `None`, since sign-in lands on Home already and the rest need no session.
#[must_use]
pub fn return_route(path: &str) -> Option<Route> {
    if !path.starts_with('/') || path.starts_with("//") || path.contains('\\') {
        return None;
    }
    let route = Route::from_str(path).ok()?;
    match route {
        Route::Home {}
        | Route::Login {}
        | Route::Register {}
        | Route::ForgotPassword {}
        | Route::PrivacyPolicy {}
        | Route::About {}
        | Route::NotFound { .. } => None,
        Route::SharedDeck { .. }
        | Route::CardNamed { .. }
        | Route::CardPrinting { .. }
        | Route::Search { .. }
        | Route::Sets {}
        | Route::SetCards { .. }
        | Route::Guides { .. }
        | Route::GuidePage { .. }
        | Route::Account {}
        | Route::Config {}
        | Route::Activity {}
        | Route::DeckList {}
        | Route::Commanders {}
        | Route::Playstyle {}
        | Route::CreateDeck {}
        | Route::EditDeck { .. }
        | Route::ViewDeck { .. }
        | Route::AddDeckCard { .. }
        | Route::RemoveDeckCard { .. }
        | Route::TuneCuts { .. }
        | Route::TuneAdds { .. } => Some(route),
    }
}

/// Saves `route` for the next sign-in in this tab. Off the browser it does
/// nothing.
pub fn remember(route: &Route) {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(store) = web_sys::window().and_then(|w| w.session_storage().ok().flatten()) else {
            return;
        };
        if store
            .set_item(RETURN_TO_KEY, &trail::tidy(route.to_string()))
            .is_err()
        {
            tracing::debug!("could not save the sign-in return path");
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = route;
    }
}

/// Whether the saved route is a card page asking for Send to, which a
/// signed-out Send to leaves before it goes to Create account. Leaves the
/// route in place for the sign-in. Off the browser it is never.
#[must_use]
pub fn asks_for_send_to() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let path = web_sys::window()
            .and_then(|w| w.session_storage().ok().flatten())
            .and_then(|store| store.get_item(RETURN_TO_KEY).ok().flatten());
        path.and_then(|path| return_route(&path))
            .is_some_and(|route| sends_to(&route))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

/// Whether `route` is a card page with its Send to asked for.
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(dead_code, reason = "read only in the browser build and the tests")
)]
fn sends_to(route: &Route) -> bool {
    matches!(
        route,
        Route::CardNamed {
            open: Some(Ask::SendTo),
            ..
        } | Route::CardPrinting {
            open: Some(Ask::SendTo),
            ..
        }
    )
}

/// The saved route, removed from storage, when it is still one
/// [`return_route`] accepts. Off the browser there is none.
#[must_use]
pub fn take() -> Option<Route> {
    #[cfg(target_arch = "wasm32")]
    {
        let store = web_sys::window().and_then(|w| w.session_storage().ok().flatten())?;
        let path = store.get_item(RETURN_TO_KEY).ok().flatten();
        if store.remove_item(RETURN_TO_KEY).is_err() {
            tracing::debug!("could not clear the sign-in return path");
        }
        return_route(&path?)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;
    use zwipe_ui::deck::view::DeckView;

    use super::*;

    #[test]
    fn a_deck_path_comes_back_as_its_route() {
        let deck_id = Uuid::from_u128(0x0123_4567_89ab_cdef_0123_4567_89ab_cdef);
        let route = Route::ViewDeck {
            deck_id,
            view: None,
        };
        assert_eq!(return_route(&route.to_string()), Some(route));
        let cards = Route::ViewDeck {
            deck_id,
            view: Some(DeckView::Cards),
        };
        assert_eq!(return_route(&cards.to_string()), Some(cards));
        assert_eq!(
            return_route("/decks/01234567-89ab-cdef-0123-456789abcdef/add"),
            Some(Route::AddDeckCard { deck_id })
        );
        assert_eq!(return_route("/account"), Some(Route::Account {}));
    }

    #[test]
    fn a_shared_deck_comes_back_after_sign_in() {
        let path = "/scotty/deck/elves/01234567-89ab-cdef-0123-456789abcdef";
        assert_eq!(
            return_route(path),
            Some(Route::SharedDeck {
                owner: "scotty".to_owned(),
                slug: "elves".to_owned(),
                token: "01234567-89ab-cdef-0123-456789abcdef".to_owned(),
                view: None,
            })
        );
    }

    #[test]
    fn a_card_page_asking_for_send_to_is_known_as_one() {
        let asked = return_route("/card/sol-ring?open=send-to");
        assert!(asked.as_ref().is_some_and(sends_to), "{asked:?}");
        let plain = return_route("/card/sol-ring");
        assert!(!plain.as_ref().is_some_and(sends_to), "{plain:?}");
    }

    #[test]
    fn anything_off_this_origin_is_refused() {
        for path in [
            "https://evil.example/decks",
            "//evil.example/decks",
            "/\\evil.example/decks",
            "\\\\evil.example",
            "javascript:alert(1)",
            "decks",
            "",
        ] {
            assert_eq!(return_route(path), None, "{path:?}");
        }
    }

    #[test]
    fn the_open_pages_and_the_signed_in_screens_come_back() {
        for path in [
            "/guides",
            "/guides/swiping",
            "/scotty/deck/elves/01234567-89ab-cdef-0123-456789abcdef",
            "/settings",
            "/activity",
            "/decks",
            "/maybeboard",
            "/playstyle",
            "/decks/new",
            "/decks/01234567-89ab-cdef-0123-456789abcdef/edit",
            "/decks/01234567-89ab-cdef-0123-456789abcdef/remove",
        ] {
            assert!(return_route(path).is_some(), "{path:?}");
        }
    }

    #[test]
    fn home_and_the_pages_that_need_no_session_are_not_kept() {
        for path in [
            "/",
            "/login",
            "/register",
            "/forgot-password",
            "/about",
            "/privacy",
            "/no/such/page",
        ] {
            assert_eq!(return_route(path), None, "{path:?}");
        }
    }
}
