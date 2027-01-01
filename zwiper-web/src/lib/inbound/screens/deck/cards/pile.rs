//! The deck pile's effects, performed: the writes, the undo log and the deck fetch behind Remove
//! and behind Cuts, whose model deals its cuts to Remove's own pile.

use std::future::Future;

use components::{Mounted, RootModel};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{ToastOptions, Toasts};
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::deck::Board;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::deck_card::{HttpCreateDeckCard, HttpPatchDeckCard};
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::deck_cards;
use zwipe_ui::screens::remove_cards::{
    self, Action, CopyChange, CopyWrite, Destination, Effect, State, Status,
};
use zwipe_ui::stack;
use zwipe_ui::stores::undo;
use zwipe_ui::telemetry::SharedUsageBuffer;
use zwipe_ui::toast::Toast;
use zwipe_ui::write_repeat::WriteKey;

use crate::inbound::card_stores::CardStores;
use crate::inbound::chrome::authed::Authed;
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::screens::not_found::deck_missing;
use crate::inbound::session::ensure_fresh::ensure_fresh;

/// How a pile's answers get back to the model that holds it: the screen's own dispatch.
pub(super) trait Dispatch: Fn(Action) + Copy + 'static {}

impl<F: Fn(Action) + Copy + 'static> Dispatch for F {}

/// What Remove's own screen shows around its pile, which Cuts doesn't.
pub(super) enum Chrome {
    /// Remove's one-time hint, to offer.
    Hint(OneTimeHint),
    /// The word the Boards row says after a swipe.
    Confirm(Toast),
    /// The same word, said without being read out.
    Quiet(Toast),
}

/// The handles that perform a pile's effects, for a screen whose model `M` holds the pile.
/// `Copy`, so every handler and task holds its own.
pub(super) struct Pile<M: 'static> {
    /// The screen's model.
    pub(super) root: RootModel<M>,
    /// The pile inside the model.
    pub(super) state_of: fn(&M) -> &State,
    /// Whether the screen is still up: once it goes, only the effects a landing write needs run.
    pub(super) mounted: Mounted,
    pub(super) navigator: Navigator,
    pub(super) toasts: Toasts,
    pub(super) authed: Authed,
    pub(super) session: Signal<Option<Session>>,
    pub(super) client: Signal<ZwipeClient>,
    pub(super) usage: Signal<SharedUsageBuffer>,
    pub(super) stores: CardStores,
    /// The side the card on top enters from after an undo, until the stack says it is in.
    pub(super) entering: Signal<Option<stack::Direction>>,
    /// Whether the server has no such deck, which the screen then says in place of the swipes.
    pub(super) missing: Signal<bool>,
    /// The failed removals the screen raises no toast for, since what it shows next says enough.
    pub(super) unsaid: fn(&ClientError) -> bool,
    /// Whether a deck read ahead of a save still out is read again once that save is in. Cuts
    /// doesn't: its pile stays as dealt while its run is up.
    pub(super) reads_again: bool,
}

impl<M> Clone for Pile<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M> Copy for Pile<M> {}

impl<M: 'static> Pile<M> {
    /// Runs `write` and hands its answer to the model, even once the screen has gone; keyed by
    /// deck and card so a card's writes reach the server in order.
    fn write<D: Dispatch>(
        self,
        dispatch: D,
        deck_id: Uuid,
        card_id: Uuid,
        write: impl Future<Output = Action> + 'static,
    ) {
        self.root.write(Some((deck_id, card_id)), async move {
            dispatch(write.await);
        });
    }

    /// Performs one of the pile's effects, feeding any answer back through `dispatch`. The three
    /// that belong to Remove's own screen come back as [`Chrome`] for it to show.
    #[expect(
        clippy::too_many_lines,
        reason = "a flat dispatch with one short arm per effect; the work lives in the methods it calls"
    )]
    pub(super) fn perform<D: Dispatch>(self, effect: Effect, dispatch: D) -> Option<Chrome> {
        let Self {
            navigator,
            toasts,
            usage,
            stores,
            mut entering,
            ..
        } = self;
        let mut undo = stores.undo;
        match effect {
            Effect::OfferHint(hint) => return Some(Chrome::Hint(hint)),
            Effect::Confirm(said) => return Some(Chrome::Confirm(said)),
            Effect::Quiet(said) => return Some(Chrome::Quiet(said)),
            Effect::FetchDeck { ticket, deck_id } => self.fetch_deck(dispatch, ticket, deck_id),
            Effect::DeleteDeckCard {
                ticket,
                deck_id,
                card_id,
            } => self.delete_card(dispatch, ticket, deck_id, card_id),
            Effect::MoveDeckCard {
                ticket,
                deck_id,
                card_id,
                to,
            } => self.move_card(dispatch, ticket, deck_id, card_id, to),
            Effect::TakeUndo {
                ticket,
                deck_id,
                claim,
            } => {
                let taken = undo.write().take_newest(deck_id, |a| claim.matches(a));
                dispatch(Action::Taken { ticket, taken });
            }
            Effect::RestoreDeckCard {
                ticket,
                deck_id,
                card,
                board,
                quantity,
                mvp_at,
                finish,
            } => {
                let request = remove_cards::restore_request(&card, board, quantity, mvp_at, finish);
                self.restore_card(dispatch, ticket, deck_id, card.scryfall_data.id, request);
            }
            Effect::RestoreBoard {
                ticket,
                deck_id,
                card_id,
                board,
            } => self.patch(
                dispatch,
                ticket,
                deck_id,
                card_id,
                remove_cards::board_request(board),
                Some(undo::UNDO_FAILED),
            ),
            Effect::RestoreStar {
                ticket,
                deck_id,
                card_id,
            } => self.patch(
                dispatch,
                ticket,
                deck_id,
                card_id,
                HttpPatchDeckCard::with_mvp(true),
                None,
            ),
            Effect::RestoreFlag {
                ticket,
                deck_id,
                card_id,
            } => self.patch(
                dispatch,
                ticket,
                deck_id,
                card_id,
                HttpPatchDeckCard::with_flagged(true),
                None,
            ),
            Effect::RecordUndo { deck_id, action } => undo.write().push(deck_id, action),
            Effect::PruneUndo { deck_id, in_deck } => {
                undo.write().drop_removals_of(deck_id, &in_deck);
            }
            Effect::Enter(side) => {
                // An undo brought the card back: its swipe, and a remove's tally, leave the
                // counts they made, if they haven't flushed yet.
                usage.peek().take_back_swipe(side.into());
                let undone = (self.state_of)(&self.root.model.peek()).undone_removal(side);
                if let Some((deck_id, oracle_id)) = undone {
                    usage.peek().take_back_removal(deck_id, oracle_id);
                }
                entering.set(Some(side));
            }
            Effect::Navigate(Destination::Previous) | Effect::Replace(Destination::Previous) => {
                navigator.go_back();
            }
            Effect::Navigate(Destination::DeckList) | Effect::Replace(Destination::DeckList) => {
                navigator.replace(Route::DeckList {});
            }
            Effect::Toast(raised) => toast::raise(toasts, &raised),
        }
        None
    }

    /// Deletes the card from the deck.
    fn delete_card<D: Dispatch>(self, dispatch: D, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        let authed = self.authed;
        let unsaid = self.unsaid;
        let failed = self
            .card_name(card_id)
            .map(|name| remove_cards::remove_failed(&name));
        self.write(dispatch, deck_id, card_id, async move {
            // A lost earlier try that removed it reads as removed.
            let deleted = authed
                .run_write_unless(
                    "remove_card",
                    WriteKey::remove_card(deck_id, card_id),
                    failed.as_deref(),
                    unsaid,
                    |c, s| async move { c.delete_deck_card(deck_id, card_id, &s).await },
                )
                .await
                .or_landed(|| ());
            landed_or_failed(ticket, deleted.is_some())
        });
    }

    /// Sends the card's new count after a cut took one copy or its undo put it back, feeding the
    /// answer back through `dispatch`.
    pub(super) fn set_copies<D: Dispatch>(self, write: CopyWrite, dispatch: D) {
        let CopyWrite {
            ticket,
            deck_id,
            card_id,
            quantity,
            change,
        } = write;
        let request = remove_cards::quantity_request(quantity);
        if change == CopyChange::PutBack {
            let failed = Some(undo::UNDO_FAILED);
            return self.patch(dispatch, ticket, deck_id, card_id, request, failed);
        }
        let authed = self.authed;
        let failed = self
            .card_name(card_id)
            .map(|name| remove_cards::remove_failed(&name));
        self.write(dispatch, deck_id, card_id, async move {
            let taken = authed
                .try_run_quiet("take_copy", |c, s| async move {
                    c.update_deck_card(deck_id, card_id, &request, &s).await
                })
                .await;
            if let Err(e) = &taken {
                authed.toast_failed(e, failed.as_deref());
            }
            landed_or_failed(ticket, taken.is_ok())
        });
    }

    /// Moves the card to the board `to`.
    fn move_card<D: Dispatch>(
        self,
        dispatch: D,
        ticket: Ticket,
        deck_id: Uuid,
        card_id: Uuid,
        to: Board,
    ) {
        let authed = self.authed;
        let failed = self
            .card_name(card_id)
            .map(|name| deck_cards::move_failed(&name, to));
        self.write(dispatch, deck_id, card_id, async move {
            let request = remove_cards::board_request(to);
            let moved = authed
                .try_run_quiet("move_card", |c, s| async move {
                    c.update_deck_card(deck_id, card_id, &request, &s).await
                })
                .await;
            if let Err(e) = &moved {
                authed.toast_failed(e, failed.as_deref());
            }
            landed_or_failed(ticket, moved.is_ok())
        });
    }

    /// The name of the deck's card `card_id`, for an error toast that names it.
    fn card_name(self, card_id: Uuid) -> Option<String> {
        (self.state_of)(&self.root.model.peek())
            .card_name(card_id)
            .map(str::to_owned)
    }

    /// Undoes a remove: creates the card again as `request` has it.
    fn restore_card<D: Dispatch>(
        self,
        dispatch: D,
        ticket: Ticket,
        deck_id: Uuid,
        card_id: Uuid,
        request: HttpCreateDeckCard,
    ) {
        self.undo_write(
            dispatch,
            ticket,
            (deck_id, card_id),
            Some(undo::UNDO_FAILED),
            async move |c, s| {
                c.create_deck_card(deck_id, &request, &s)
                    .await
                    .map(|deck_card| Action::Restored {
                        ticket,
                        deck_card: Box::new(deck_card),
                    })
            },
        );
    }

    /// Fetches the deck: a deck the server doesn't have is [`DeckMissing`], said in place of the
    /// swipes with no toast.
    fn fetch_deck<D: Dispatch>(self, dispatch: D, ticket: Ticket, deck_id: Uuid) {
        let authed = self.authed;
        let mut missing = self.missing;
        // The page says a load failed. A deck already on it stays there, so a refresh toasts.
        let said = if (self.state_of)(&self.root.model.peek()).status() == Status::Loading {
            |_: &ClientError| true
        } else {
            deck_missing
        };
        spawn(async move {
            // This deck's writes out land first, so the deck read back holds them, unless one stalls.
            components::writes_settled(
                deck_id,
                crate::outbound::timer::sleep(components::SETTLE_WAIT),
            )
            .await;
            // A read sent after a refused write runs in the root, so the page can go first.
            if !self.mounted.get() {
                return;
            }
            // Asked before the request, so a save that lands during the read still counts.
            let early = self.reads_again && components::writes_out(deck_id);
            let deck = authed
                .try_run_on_page("load_deck", said, |c, s| async move {
                    c.fetch_deck(deck_id, &s).await
                })
                .await;
            if !self.mounted.get() {
                return;
            }
            let landed = deck.is_ok();
            dispatch(match deck {
                Ok(deck) => Action::Loaded {
                    ticket,
                    deck: Box::new(deck),
                },
                Err(ClientError::NotFound(_)) => {
                    missing.set(true);
                    return;
                }
                Err(_) => Action::Failed { ticket },
            });
            if landed && early {
                components::once_settled(deck_id, self.mounted, || dispatch(Action::Settled)).await;
            }
        });
    }

    /// Patches the card back as an undo left it: its board, or its star or flag. A failure toasts
    /// `failed`, or the server's word without one.
    fn patch<D: Dispatch>(
        self,
        dispatch: D,
        ticket: Ticket,
        deck_id: Uuid,
        card_id: Uuid,
        request: HttpPatchDeckCard,
        failed: Option<&'static str>,
    ) {
        self.undo_write(
            dispatch,
            ticket,
            (deck_id, card_id),
            failed,
            async move |c, s| {
                c.update_deck_card(deck_id, card_id, &request, &s)
                    .await
                    .map(|_| Action::Landed { ticket })
            },
        );
    }

    /// An undo's call: refreshes the session, then runs `call`. A refresh that fails toasts and
    /// stops the card's entrance; a call that fails toasts `failed`, or the server's word.
    fn undo_write<D: Dispatch, Fut>(
        self,
        dispatch: D,
        ticket: Ticket,
        (deck_id, card_id): (Uuid, Uuid),
        failed: Option<&'static str>,
        call: impl FnOnce(ZwipeClient, Session) -> Fut + 'static,
    ) where
        Fut: Future<Output = Result<Action, ClientError>>,
    {
        let Self {
            toasts,
            session,
            client,
            mounted,
            mut entering,
            ..
        } = self;
        self.write(dispatch, deck_id, card_id, async move {
            let fresh = match ensure_fresh(session, client).await {
                Ok(fresh) => fresh,
                Err(e) => {
                    toasts.error(
                        components::carry_title(&e.to_user_message()),
                        ToastOptions::default(),
                    );
                    if mounted.get() {
                        entering.set(None);
                    }
                    return Action::Failed { ticket };
                }
            };
            let http = client.peek().clone();
            call(http, fresh).await.unwrap_or_else(|e| {
                tracing::warn!("undo failed: {e}");
                let said = failed.map_or_else(|| e.to_user_message(), str::to_owned);
                toasts.error(components::carry_title(&said), ToastOptions::default());
                Action::Failed { ticket }
            })
        });
    }
}

/// [`Action::Landed`] for a write that `landed`, else [`Action::Failed`].
fn landed_or_failed(ticket: Ticket, landed: bool) -> Action {
    if landed {
        Action::Landed { ticket }
    } else {
        Action::Failed { ticket }
    }
}
