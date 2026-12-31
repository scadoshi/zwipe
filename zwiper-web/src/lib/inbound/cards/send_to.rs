//! Send to on the web: the popup above the signed-in screens. It loads the user's decks once signed
//! in and again as it opens, most recently changed first, leaves out the deck the page under it is
//! on, and adds the card to the deck clicked, on the board picked, as a write that runs to its end
//! even if the page goes first. A send from a deck's page goes on that deck's undo.

use components::{SendTo, SendToPopup, TOAST_NORMAL, TOAST_QUICK, spawn_deck_write};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::Board;
use zwipe_core::http::contracts::deck_card::HttpPatchDeckCard;
use zwipe_ui::send_to::{self, SendUndo, Target};
use zwipe_ui::telemetry::vocabulary::component;
use zwipe_ui::write_repeat::{Verdict, WriteKey};

use crate::inbound::card_stores::CardStores;
use crate::inbound::chrome::authed::use_authed;
use crate::inbound::router::Route;

/// Provides [`SendTo`] to the pages under it, and returns it for [`SendToHost`].
pub fn use_send_to() -> SendTo {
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

/// The Send to popup for `send_to`, beside the pages it serves.
#[component]
pub fn SendToHost(send_to: SendTo) -> Element {
    let SendTo {
        open,
        card,
        picked,
        signed_in,
    } = send_to;
    let route = use_route::<Route>();
    let current = deck_of(&route);
    let authed = use_authed().in_component(component::SEND_TO_SHEET);
    let toast = use_toast();
    let CardStores { mut undo, .. } = use_context();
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
            let loaded = if asked {
                let held = decks.peek().is_some();
                authed.try_run_load("send_to_decks", held, call).await.ok()
            } else {
                authed.run_quiet("send_to_decks", call).await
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
                spawn_deck_write(target.id, Uuid::new_v4(), async move {
                    let added = authed
                        .try_run_quiet("send_to", |c, s| async move {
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
                                undo.write().push(from, entry);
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

/// Takes back the `copies` a Send to put on `board` in the deck `deck_id`: reads the card's row
/// there, then lowers it by that many or deletes it ([`send_to::send_undo`]). `Ok(false)` when
/// the row moved boards or left, which it leaves alone.
///
/// # Errors
///
/// Returns the [`ClientError`] of the read, the lowering or the delete.
pub(crate) async fn take_back(
    client: &ZwipeClient,
    session: &Session,
    deck_id: Uuid,
    card_id: Uuid,
    board: Board,
    copies: i32,
) -> Result<bool, ClientError> {
    let deck = client.fetch_deck(deck_id, session).await?;
    let row = deck
        .entries
        .iter()
        .find(|e| e.deck_card.scryfall_data_id == card_id)
        .map(|e| &e.deck_card);
    match send_to::send_undo(row, board, copies) {
        None => Ok(false),
        Some(SendUndo::Remove) => client
            .delete_undone_deck_card(deck_id, card_id, session)
            .await
            .map(|()| true),
        Some(SendUndo::Lower(quantity)) => {
            let request = HttpPatchDeckCard::new(Some(*quantity), None);
            client
                .update_deck_card(deck_id, card_id, &request, session)
                .await
                .map(|_| true)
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
fn deck_of(route: &Route) -> Option<Uuid> {
    if let Route::ViewDeck { deck_id, .. }
    | Route::EditDeck { deck_id }
    | Route::AddDeckCard { deck_id }
    | Route::RemoveDeckCard { deck_id }
    | Route::TuneCuts { deck_id }
    | Route::TuneAdds { deck_id } = route
    {
        Some(*deck_id)
    } else {
        None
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
    fn a_deck_page_names_its_deck_and_others_none() {
        let id = Uuid::from_u128(7);
        assert_eq!(
            deck_of(&Route::ViewDeck {
                deck_id: id,
                view: None
            }),
            Some(id)
        );
        assert_eq!(deck_of(&Route::AddDeckCard { deck_id: id }), Some(id));
        assert_eq!(deck_of(&Route::Commanders {}), None);
        assert_eq!(deck_of(&Route::Home {}), None);
    }
}
