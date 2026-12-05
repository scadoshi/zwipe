//! The layout over every authed route.

use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::use_toast;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_ui::deck::create_gate;

use crate::inbound::caches::CreateDeckSeed;
use crate::inbound::cards::send_to::{SendToHost, use_send_to};
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::session::return_to;

/// Provides Create deck to every card's details under the gate: the create gate, then the Create
/// deck form with the card in the commander slot.
fn use_create_deck_from(navigator: Navigator, session: Signal<Option<Session>>) {
    let seed: CreateDeckSeed = use_context();
    let toasts = use_toast();
    let create = use_callback(move |card: Card| {
        let verified = session
            .peek()
            .as_ref()
            .is_none_or(|s| s.user.email_verified_at.is_some());
        match create_gate(verified, 0) {
            Ok(()) => {
                let mut slot = seed.0;
                slot.set(Some(card));
                navigator.push(Route::CreateDeck {});
            }
            Err(warning) => toast::raise(toasts, &warning),
        }
    });
    use_context_provider(|| components::CreateDeckFrom(create));
}

/// Renders the matched authed route while a live session exists, and sends
/// the user to Login, silently, the moment it does not. A gate that opens
/// with no live session (a signed-out load or link) saves the route first,
/// so sign-in returns to it; a logout from inside does not.
#[component]
pub fn AuthGate() -> Element {
    let navigator = use_navigator();
    let route = use_route::<Route>();
    let session: Signal<Option<Session>> = use_context();
    let has_session = use_memo(move || session().is_some_and(|current| !current.is_expired()));
    let opened_signed_out = use_hook(|| !*has_session.peek());
    let send_to = use_send_to();
    use_create_deck_from(navigator, session);

    use_effect(move || {
        if !has_session() {
            if opened_signed_out {
                return_to::remember(&route);
            }
            navigator.push(Route::Login {});
        }
    });

    if has_session() {
        rsx! {
            Outlet::<Route> {}
            SendToHost { send_to }
        }
    } else {
        rsx! {}
    }
}
