//! The deck pile's effects, performed: the writes, the undo log and the deck fetch behind Remove
//! and behind Cuts, whose model deals its cuts to Remove's own pile.

use std::future::Future;

use components::{Mounted, RootModel, ToastOptions, Toasts};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::deck_card::{HttpCreateDeckCard, HttpPatchDeckCard};
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::remove_cards::{
    self, Action, CopyChange, CopyWrite, Destination, Effect, State, Status, UndoClaim,
};
use zwipe_ui::stack;
use zwipe_ui::stores::undo as shared_undo;
use zwipe_ui::toast::Toast;
use zwipe_ui::write_repeat::WriteKey;

use crate::inbound::components::auth::authed::Authed;
use crate::inbound::components::auth::ensure_session::EnsureFresh;
use crate::inbound::components::interactions::swipe::direction::Direction;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::{component, screen};
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::inbound::screens::deck::card::components::undo_log::{UndoAction, UndoStore};
use crate::inbound::screens::deck::missing_deck;

/// How a pile's answers get back to the model that holds it: the screen's own dispatch.
pub(super) trait Dispatch: Fn(Action) + Copy + 'static {}

impl<F: Fn(Action) + Copy + 'static> Dispatch for F {}

/// What Remove's own screen shows around its pile, which Cuts doesn't.
pub(super) enum Chrome {
    /// Remove's one-time hint, to offer.
    Hint(OneTimeHint),
    /// The word the Boards row says after a swipe.
    Said(Toast),
}

/// The handles that perform a pile's effects, for a screen whose model `M` holds the pile.
/// `Copy`, so every handler and task holds its own.
pub(super) struct Pile<M: 'static> {
    /// The screen's model and its writes out, in the root, so a write that answers after the
    /// screen goes still lands.
    pub(super) root: RootModel<M>,
    /// The pile inside the model.
    pub(super) state_of: fn(&M) -> &State,
    /// Whether the screen is still up; once it goes only the effects that settle a write run.
    pub(super) mounted: Mounted,
    pub(super) navigator: Navigator,
    pub(super) toast: Toasts,
    pub(super) authed: Authed,
    pub(super) session: Signal<Option<Session>>,
    pub(super) client: Signal<ZwipeClient>,
    pub(super) usage_buffer: Signal<UsageBuffer>,
    pub(super) undo_store: UndoStore,
    /// The side the top card enters from after an undo; the swipe stack clears it when the
    /// entrance ends.
    pub(super) entering: Signal<Option<Direction>>,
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

    /// Performs one of the pile's effects, feeding any answer back through `dispatch`. The ones
    /// that belong to Remove's own screen come back as [`Chrome`] for it to show.
    pub(super) fn perform<D: Dispatch>(self, effect: Effect, dispatch: D) -> Option<Chrome> {
        let Self {
            navigator,
            toast,
            authed,
            mut undo_store,
            mut entering,
            ..
        } = self;
        match effect {
            Effect::OfferHint(hint) => return Some(Chrome::Hint(hint)),
            Effect::Confirm(said) | Effect::Quiet(said) => return Some(Chrome::Said(said)),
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
            } => {
                let request = remove_cards::board_request(to);
                self.write(dispatch, deck_id, card_id, async move {
                    let reply = authed
                        .run("move_card", |c, s| async move {
                            c.update_deck_card(deck_id, card_id, &request, &s).await
                        })
                        .await;
                    match reply {
                        Some(_) => Action::Landed { ticket },
                        None => Action::Failed { ticket },
                    }
                });
            }
            Effect::TakeUndo {
                ticket,
                deck_id,
                claim,
            } => {
                let taken = undo_store.take_newest(deck_id, |a| claims(claim, a));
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
            } => {
                let request = remove_cards::board_request(board);
                self.undo_patch(dispatch, ticket, deck_id, card_id, request);
            }
            mark @ (Effect::RestoreStar { .. } | Effect::RestoreFlag { .. }) => {
                self.restore_mark(dispatch, &mark);
            }
            Effect::RecordUndo { deck_id, action } => {
                undo_store.record(deck_id, action);
            }
            Effect::PruneUndo { deck_id, in_deck } => {
                undo_store.drop_removals_of(deck_id, &in_deck);
            }
            Effect::Enter(side) => {
                // An undo brought the card back: its swipe, and a remove's tally, leave the
                // counts they made, if they haven't flushed yet.
                self.usage_buffer.peek().take_back_swipe(side);
                let undone = (self.state_of)(&self.root.model.peek()).undone_removal(side);
                if let Some((deck_id, oracle_id)) = undone {
                    self.usage_buffer
                        .peek()
                        .take_back_removal(deck_id, oracle_id);
                }
                entering.set(Some(direction(side)));
            }
            Effect::Navigate(Destination::Previous) | Effect::Replace(Destination::Previous) => {
                navigator.go_back();
            }
            Effect::Navigate(Destination::DeckList) | Effect::Replace(Destination::DeckList) => {
                navigator.replace(Router::DeckList {});
            }
            Effect::Toast(raised) => ui_toast::raise(toast, raised),
        }
        None
    }

    /// Fetches the deck and answers with [`Action::Loaded`], [`Action::Gone`] or
    /// [`Action::Failed`].
    fn fetch_deck<D: Dispatch>(self, dispatch: D, ticket: Ticket, deck_id: Uuid) {
        let authed = self.authed;
        // The page says a load failed. A deck already on it stays there, so a refresh toasts, and
        // so does a gone deck, which leaves for the deck list.
        let said = if (self.state_of)(&self.root.model.peek()).status() == Status::Loading {
            |e: &ClientError| !e.is_deck_gone()
        } else {
            |_: &ClientError| false
        };
        spawn(async move {
            // This deck's writes out land first, so the deck read back holds them, unless one stalls.
            ::components::writes_settled(
                deck_id,
                crate::outbound::timer::sleep(::components::SETTLE_WAIT),
            )
            .await;
            // A read sent after a refused write runs in the root, so the page can go first.
            if !self.mounted.get() {
                return;
            }
            // Asked before the request, so a save that lands during the read still counts.
            let early = self.reads_again && ::components::writes_out(deck_id);
            let deck = authed
                .try_run_on_page("load_deck", said, |c, s| async move {
                    c.fetch_deck(deck_id, &s).await
                })
                .await;
            if !self.mounted.get() {
                return;
            }
            let landed = deck.is_ok();
            dispatch(missing_deck::settle(
                deck,
                |deck| Action::Loaded {
                    ticket,
                    deck: Box::new(deck),
                },
                Action::Gone { ticket },
                Action::Failed { ticket },
            ));
            if landed && early {
                ::components::once_settled(deck_id, self.mounted, || dispatch(Action::Settled))
                    .await;
            }
        });
    }

    /// Undoes a remove: creates the card again with its board, copies and star.
    fn restore_card<D: Dispatch>(
        self,
        dispatch: D,
        ticket: Ticket,
        deck_id: Uuid,
        card_id: Uuid,
        request: HttpCreateDeckCard,
    ) {
        let Self { toast, client, .. } = self;
        // Facade holdout: staged compensation (refresh failure cancels the
        // entrance; a failed call leaves the removal standing).
        self.write(dispatch, deck_id, card_id, async move {
            let Some(session) = self.fresh_session().await else {
                return Action::Failed { ticket };
            };
            match client().create_deck_card(deck_id, &request, &session).await {
                Ok(deck_card) => Action::Restored {
                    ticket,
                    deck_card: Box::new(deck_card),
                },
                Err(e) => {
                    tracing::warn!("undo remove (create deck card) failed: {e}");
                    toast.error(
                        components::carry_title(shared_undo::UNDO_FAILED),
                        ToastOptions::default(),
                    );
                    Action::Failed { ticket }
                }
            }
        });
    }

    /// Deletes the card from the deck and answers with [`Action::Landed`] or [`Action::Failed`].
    fn delete_card<D: Dispatch>(self, dispatch: D, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        let authed = self.authed;
        let unsaid = self.unsaid;
        self.write(dispatch, deck_id, card_id, async move {
            // A lost earlier try that removed it reads as removed.
            let reply = authed
                .run_write_unless(
                    component::NONE,
                    "remove_card",
                    WriteKey::remove_card(deck_id, card_id),
                    unsaid,
                    |c, s| async move { c.delete_deck_card(deck_id, card_id, &s).await },
                )
                .await
                .or_landed(|| ());
            match reply {
                Some(()) => Action::Landed { ticket },
                None => Action::Failed { ticket },
            }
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
            return self.undo_patch(dispatch, ticket, deck_id, card_id, request);
        }
        let authed = self.authed;
        self.write(dispatch, deck_id, card_id, async move {
            let reply = authed
                .run("take_copy", |c, s| async move {
                    c.update_deck_card(deck_id, card_id, &request, &s).await
                })
                .await;
            match reply {
                Some(_) => Action::Landed { ticket },
                None => Action::Failed { ticket },
            }
        });
    }

    /// Undoes a move or a copy taken: sends `request`, which puts the card's row back.
    fn undo_patch<D: Dispatch>(
        self,
        dispatch: D,
        ticket: Ticket,
        deck_id: Uuid,
        card_id: Uuid,
        request: HttpPatchDeckCard,
    ) {
        let Self { toast, client, .. } = self;
        // Facade holdout: staged compensation (refresh failure cancels the
        // entrance; a failed call leaves the swipe standing).
        self.write(dispatch, deck_id, card_id, async move {
            let Some(session) = self.fresh_session().await else {
                return Action::Failed { ticket };
            };
            match client()
                .update_deck_card(deck_id, card_id, &request, &session)
                .await
            {
                Ok(_) => Action::Landed { ticket },
                Err(e) => {
                    tracing::warn!("undo swipe (update deck card) failed: {e}");
                    toast.error(
                        components::carry_title(shared_undo::UNDO_FAILED),
                        ToastOptions::default(),
                    );
                    Action::Failed { ticket }
                }
            }
        });
    }

    /// Stars ([`Effect::RestoreStar`]) or flags ([`Effect::RestoreFlag`]) the card again once an
    /// undo has put it back; a refusal shows the server's word and the card stays back without the
    /// mark. Any other effect does nothing.
    fn restore_mark<D: Dispatch>(self, dispatch: D, effect: &Effect) {
        let (ticket, deck_id, card_id, request) = if let Effect::RestoreStar {
            ticket,
            deck_id,
            card_id,
        } = *effect
        {
            (ticket, deck_id, card_id, HttpPatchDeckCard::with_mvp(true))
        } else if let Effect::RestoreFlag {
            ticket,
            deck_id,
            card_id,
        } = *effect
        {
            (
                ticket,
                deck_id,
                card_id,
                HttpPatchDeckCard::with_flagged(true),
            )
        } else {
            return;
        };
        let Self { toast, client, .. } = self;
        self.write(dispatch, deck_id, card_id, async move {
            let Some(session) = self.fresh_session().await else {
                return Action::Failed { ticket };
            };
            match client()
                .update_deck_card(deck_id, card_id, &request, &session)
                .await
            {
                Ok(_) => Action::Landed { ticket },
                Err(e) => {
                    tracing::warn!("undo mark (update deck card) failed: {e}");
                    toast.error(
                        components::carry_title(&e.to_user_message()),
                        ToastOptions::default(),
                    );
                    Action::Failed { ticket }
                }
            }
        });
    }

    /// A fresh session for an undo's call. On failure it reports the error,
    /// raises its toast and cancels the entrance.
    async fn fresh_session(self) -> Option<Session> {
        let Self {
            toast,
            session,
            client,
            usage_buffer,
            mut entering,
            ..
        } = self;
        match session.ensure_fresh(client).await {
            Ok(session) => Some(session),
            Err(e) => {
                usage_buffer.peek().report_error(
                    screen::DECK_CARD_REMOVE,
                    component::NONE,
                    "undo_remove",
                    &e,
                );
                toast.error(
                    components::carry_title(&e.to_user_message()),
                    ToastOptions::default(),
                );
                if self.mounted.get() {
                    entering.set(None);
                }
                None
            }
        }
    }
}

/// The app's swipe direction for a side the model names.
fn direction(side: stack::Direction) -> Direction {
    match side {
        stack::Direction::Left => Direction::Left,
        stack::Direction::Right => Direction::Right,
        stack::Direction::Up => Direction::Up,
    }
}

/// Whether `action` is the undo log entry `claim` takes back.
fn claims(claim: UndoClaim, action: &UndoAction) -> bool {
    match (claim, action) {
        (UndoClaim::Removed { card_id }, UndoAction::Removed { entry, .. }) => {
            entry.card.scryfall_data.id == card_id
        }
        (
            UndoClaim::MovedBoard { card_id, from },
            UndoAction::MovedBoard {
                card_id: moved,
                from: left,
                ..
            },
        ) => *moved == card_id && *left == from,
        (
            UndoClaim::TookOne { card_id },
            UndoAction::QuantityChanged {
                card_id: changed,
                net: -1,
                ..
            },
        ) => *changed == card_id,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use dioxus::history::{History, MemoryHistory};
    use reqwest::Url;

    use super::*;
    use crate::inbound::components::auth::authed::use_authed;
    use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen};
    use crate::inbound::screens::deck::card::components::undo_log::{UndoLog, use_undo_store};

    thread_local! {
        /// The open cards' log length, then the parked stack's, once a swipe is recorded.
        static SEEN: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    }

    #[derive(Clone, Debug, PartialEq, Routable)]
    enum Route {
        #[route("/")]
        Swiped {},
    }

    /// A pile whose swipe lands while the deck's cards screen is open.
    #[component]
    fn Swiped() -> Element {
        let undo_store = use_undo_store();
        let log = UndoLog(use_signal(Vec::new));
        let pile = Pile {
            root: RootModel::use_new(State::new),
            state_of: |state| state,
            mounted: components::use_mounted(),
            navigator: use_navigator(),
            toast: components::use_toast(),
            authed: use_authed(Screen::Deck(DeckScreen::CardRemove)),
            session: use_context(),
            client: use_context(),
            usage_buffer: use_context(),
            undo_store,
            entering: use_signal(|| None),
            unsaid: |_| false,
            reads_again: true,
        };
        use_hook(move || {
            let deck_id = Uuid::from_u128(1);
            let mut store = undo_store;
            store.attach(deck_id, log);
            let action = UndoAction::Added {
                card_id: Uuid::from_u128(2),
                card_name: "Island".to_owned(),
            };
            pile.perform(Effect::RecordUndo { deck_id, action }, |_| {});
            SEEN.set(Some((log.0.peek().len(), store.restore(deck_id).len())));
        });
        rsx! {}
    }

    fn app() -> Element {
        use_context_provider(|| Signal::new(None::<Session>));
        use_context_provider(|| {
            Signal::new(ZwipeClient::new(Url::parse("http://127.0.0.1:9").unwrap()))
        });
        use_context_provider(|| Signal::new(UsageBuffer::new()));
        rsx! {
            components::ToastStack { default_duration: components::TOAST_NORMAL,
                Router::<Route> {}
            }
        }
    }

    #[test]
    fn a_swipe_that_lands_with_the_cards_open_is_on_their_undo() {
        let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path("/"));
        let mut dom = VirtualDom::new(app);
        dom.provide_root_context(history);
        dom.rebuild_in_place();
        assert_eq!(
            SEEN.get(),
            Some((1, 0)),
            "on the open cards' log, not under it"
        );
    }
}
