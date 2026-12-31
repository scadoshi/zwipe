//! Send to in the app: the popup above the signed-in screens. It loads the user's decks once signed
//! in and again as it opens, most recently changed first, leaves out the deck the screen under it
//! is on, and adds the card to the deck tapped, on the board picked, as one of that deck's saves,
//! so it runs to its end even if the screen goes first and a read of that deck waits for it. A send from a deck's screen goes on
//! that deck's undo.

use components::{
    SendTo, SendToPopup, TOAST_NORMAL, TOAST_QUICK, ToastOptions, spawn_deck_write, use_toast,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::Board;
use zwipe_ui::send_to::{self, Target};
use zwipe_ui::write_repeat::{Verdict, WriteKey};

use crate::inbound::components::auth::authed::use_authed;
use crate::inbound::components::telemetry::vocabulary::{
    AuthScreen, DeckScreen, ProfileScreen, Screen, component,
};
use crate::inbound::router::Router;
use crate::inbound::screens::deck::card::components::undo_log::UndoStore;

/// Provides [`SendTo`] to the screens under it, and returns it for [`SendToHost`].
pub(crate) fn use_send_to() -> SendTo {
    let send_to = SendTo {
        open: use_signal(|| false),
        card: use_signal(|| None::<Card>),
        picked: use_signal(|| false),
        signed_in: use_signed_in().into(),
    };
    use_context_provider(|| send_to)
}

/// Whether the session holds an unexpired login, as it changes.
fn use_signed_in() -> Memo<bool> {
    let session: Signal<Option<Session>> = use_context();
    use_memo(move || session.read().as_ref().is_some_and(|s| !s.is_expired()))
}

/// The Send to popup for `send_to`, beside the screens it serves.
#[component]
pub(crate) fn SendToHost(send_to: SendTo) -> Element {
    let SendTo {
        open,
        card,
        picked,
        signed_in,
    } = send_to;
    let route = use_route::<Router>();
    let current = deck_of(&route);
    let screen = host_screen(&route);
    let authed = use_authed(screen);
    let toast = use_toast();
    let undo_store: UndoStore = use_context();
    let mut decks = use_signal(|| None::<Vec<Target>>);
    let mut failed = use_signal(|| false);
    // The decks load once signed in, so the first open already lists them at full size, and
    // again at each open for any change since, the last list showing until the new one lands. With no list
    // held the popup says a failure itself.
    let load = use_callback(move |asked: bool| {
        failed.set(false);
        spawn(async move {
            // Ahead of an open nobody waits on the list, and opening Send to asks again.
            let call = |c: ZwipeClient, s: Session| async move {
                components::known_decks::note(s.user.id, c.fetch_deck_profiles(&s).await)
            };
            let (at, op) = (component::SEND_TO_SHEET, "send_to_decks");
            let loaded = if asked {
                let held = decks.peek().is_some();
                authed.try_run_load_at(at, op, held, call).await.ok()
            } else {
                authed.run_quiet_at(at, op, call).await
            };
            match loaded {
                Some(loaded) => decks.set(Some(send_to::recent_first(&loaded))),
                None => failed.set(true),
            }
        });
    });
    use_effect(move || {
        if !signed_in() {
            if decks.peek().is_some() {
                decks.set(None);
            }
            return;
        }
        let asked = open();
        if asked || decks.peek().is_none() {
            load.call(asked);
        }
    });
    rsx! {
        SendToPopup {
            open,
            decks: decks(),
            current,
            failed: failed(),
            on_retry: move |()| load.call(true),
            on_send: move |(target, board): (Target, Board)| {
                let Some(sent) = card.peek().clone() else {
                    return;
                };
                let done = if *picked.peek() {
                    send_to::sent_printing(&target.name, board, &sent.scryfall_data.set_name)
                } else {
                    send_to::sent(&target.name, board)
                };
                let mut open = open;
                open.set(false);
                let request = send_to.request(&sent, board);
                // Counted as the other deck's save, so opening that deck waits for it.
                spawn_deck_write(target.id, Uuid::new_v4(), async move {
                    let added = authed
                        .try_run_quiet_at(component::SEND_TO_SHEET, "send_to", |c, s| async move {
                            c.create_deck_card(target.id, &request, &s).await
                        })
                        .await;
                    let key = WriteKey::add(target.id, sent.scryfall_data.id);
                    // A lost earlier try that landed reads as sent.
                    let added = match authed.settle(key, &added) {
                        Verdict::LandedEarlier => Ok(()),
                        Verdict::Done | Verdict::Failed => added.map(|_| ()),
                    };
                    match added {
                        Ok(()) => {
                            if let Some((from, entry)) = send_to::undo_entry(
                                current,
                                &target,
                                board,
                                sent.scryfall_data.id,
                                &sent.scryfall_data.name,
                            ) {
                                let mut undo_store = undo_store;
                                undo_store.record(from, entry);
                            }
                            toast.info(
                                done,
                                ToastOptions::default().duration(TOAST_QUICK),
                            );
                        }
                        Err(e) => {
                            toast.error(
                                failure_message(&e, &target.name),
                                ToastOptions::default().duration(TOAST_NORMAL),
                            );
                        }
                    }
                });
            },
        }
    }
}

/// What a failed send toasts: the deck by name when it already holds the card, which leaves with
/// the screen, else the error's own plain words, which carry over as every failure does.
fn failure_message(error: &ClientError, deck: &str) -> String {
    if matches!(error, ClientError::Conflict(_)) {
        send_to::already_in(deck)
    } else {
        components::carry_title(&error.to_user_message())
    }
}

/// The deck `route` is on, if any.
fn deck_of(route: &Router) -> Option<Uuid> {
    if let Router::ViewDeck { deck_id, .. }
    | Router::EditDeck { deck_id }
    | Router::AddDeckCard { deck_id }
    | Router::RemoveDeckCard { deck_id }
    | Router::TuneCuts { deck_id }
    | Router::TuneAdds { deck_id } = route
    {
        Some(*deck_id)
    } else {
        None
    }
}

/// The screen a Send to opened over, for its error reports.
const fn host_screen(route: &Router) -> Screen {
    match route {
        Router::Login {} => Screen::Auth(AuthScreen::Login),
        Router::Register {} => Screen::Auth(AuthScreen::Register),
        Router::ForgotPassword {} => Screen::Auth(AuthScreen::ForgotPassword),
        Router::About {} => Screen::Changelog,
        Router::Home {} | Router::PrivacyPolicy {} => Screen::Home,
        Router::Account {} => Screen::Profile(ProfileScreen::Main),
        Router::Config {} => Screen::Profile(ProfileScreen::Settings),
        Router::Activity {} => Screen::Activity,
        Router::DeckList {} => Screen::Deck(DeckScreen::List),
        Router::Commanders {} => Screen::CommanderMaybeboard,
        Router::Playstyle {} => Screen::SuggestedCommanders,
        Router::CreateDeck => Screen::Deck(DeckScreen::Create),
        Router::EditDeck { .. } => Screen::Deck(DeckScreen::Edit),
        Router::ViewDeck { .. } => Screen::Deck(DeckScreen::View),
        Router::AddDeckCard { .. } | Router::TuneAdds { .. } => Screen::Deck(DeckScreen::CardAdd),
        Router::RemoveDeckCard { .. } | Router::TuneCuts { .. } => {
            Screen::Deck(DeckScreen::CardRemove)
        }
        Router::CardNamed { .. }
        | Router::CardPrinting { .. }
        | Router::Search { .. }
        | Router::Sets {}
        | Router::SetCards { .. } => Screen::Card,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duplicate_names_the_deck_it_went_to_and_other_errors_keep_their_words() {
        let duplicate = ClientError::Conflict("That card is already in this deck".to_owned());
        assert_eq!(failure_message(&duplicate, "Krenko"), "Already in Krenko");
        let limit = ClientError::UnprocessableEntity("Card limit reached".to_owned());
        assert_eq!(
            failure_message(&limit, "Krenko"),
            components::carry_title(&limit.to_user_message()),
            "a failure carries over"
        );
    }

    #[test]
    fn a_deck_screen_names_its_deck_and_others_none() {
        let id = Uuid::from_u128(7);
        assert_eq!(
            deck_of(&Router::ViewDeck {
                deck_id: id,
                view: None
            }),
            Some(id)
        );
        assert_eq!(deck_of(&Router::AddDeckCard { deck_id: id }), Some(id));
        assert_eq!(deck_of(&Router::RemoveDeckCard { deck_id: id }), Some(id));
        assert_eq!(deck_of(&Router::TuneCuts { deck_id: id }), Some(id));
        assert_eq!(deck_of(&Router::TuneAdds { deck_id: id }), Some(id));
        assert_eq!(deck_of(&Router::Commanders {}), None);
        assert_eq!(deck_of(&Router::Home {}), None);
    }
}
