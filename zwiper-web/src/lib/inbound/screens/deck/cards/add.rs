//! Add cards: swipe search results or the maybeboard into the deck.
//!
//! Right adds a copy to the main deck, left skips the card for a week, up
//! sends it to the maybeboard and down undoes, by drag, the arrow keys or
//! the four buttons under the card. On a wide window the card's details sit
//! beside it, and the filter opens as the drawer from the funnel;
//! below that it is a side panel behind `Filter`. Ctrl+Z also undoes, F
//! flips the card, P opens its printings and R is `Refresh`.
//!
//! What the screen knows and does is `zwipe_ui::screens::add_cards`, the model the app drives too;
//! this file draws its state, performs its effects and keeps the gestures, keys, image easing and
//! the sheets. Leaving parks the search stack and the filters in the root stores, so coming back
//! to the same deck resumes where swiping stopped, and a write still out when the screen goes
//! lands in the model and records its undo entry.

use std::collections::HashMap;
use std::future::Future;

use components::icons::{BoltIcon, DockIcon, REFRESH};
use components::keys::{use_page_keys_through, use_undo_key};
use components::swipe_stack::{
    self, Swipe, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::{
    CardGhost, Chip, DockButtonGhost, DockCount, DockCountGhost, DockEye, DockFilter, LoadFailed,
    Mounted, PileEnd, PrintingsFace, SheetFrame, SheetWide, Surface, next_card_face,
    open_on_shown_face, reset_image_ease, spawn_write, spawn_write_in_order, use_back_online,
    use_details_eye, use_mounted,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{ToastOptions, Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::domain::deck::Board;
use zwipe_ui::filter::draft::{ResetRule, SheetConfig};
use zwipe_ui::generation::Ticket;
use zwipe_ui::hint::Role;
use zwipe_ui::screens::add_cards::{self, Action, Destination, Effect, Pile, Source, State};
use zwipe_ui::stack;
use zwipe_ui::stores::filters::FilterScope;
use zwipe_ui::stores::undo;
use zwipe_ui::telemetry::SharedUsageBuffer;
use zwipe_ui::telemetry::vocabulary::{DeckScreen, Screen};
use zwipe_ui::timing::PILE_REVEAL_FALLBACK;
use zwipe_ui::toast::{Toast, ToastKind};
use zwipe_ui::write_repeat::{self, WriteKey, Written};

use super::{SwipeDetails, SwipeStats};
use crate::inbound::card_filter::CardFilterPanel;
use crate::inbound::card_stores::CardStores;
use crate::inbound::cards::card_info::{
    CardDetailsSheet, DETAILS_DRAWER_CLASS, THROUGH_DRAWER_KEYS,
};
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::swipe_confirm::{
    SwipeConfirm, SwipeScreenChips, SwipeSourceRow, use_swipe_confirm,
};
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::media::{FULL_NAV_PX, use_min_width};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, open_and_record_hint};
use crate::inbound::chrome::shortcuts::{self, ADD_LABELS, Shortcut, ShortcutsScreen, SwipeLabels};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::chrome::toast;
use crate::inbound::root_signal::use_root_signal;
use crate::inbound::router::Route;
use crate::inbound::session::ensure_fresh::ensure_fresh;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;
use crate::outbound::timer;

/// The swipe directions the Search pile takes.
const ALL_SWIPES: [Swipe; 4] = [Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down];

/// The swipe directions the maybeboard pile takes: no up, its cards are there already.
const MAYBEBOARD_SWIPES: [Swipe; 3] = [Swipe::Left, Swipe::Right, Swipe::Down];

/// The writes the model has out, and whether the screen has gone. Both it and the model live in
/// the root, so a write that answers after the screen goes still lands in the model; the last one
/// to land drops them.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Writes {
    out: u32,
    gone: bool,
}

/// The screen's model with the handles that perform its effects. `Copy`, so every handler and
/// task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    writes: Signal<Writes>,
    /// Whether this screen is still up: once it goes, only the effects a landing write needs run.
    mounted: Mounted,
    deck_id: Uuid,
    navigator: Navigator,
    toasts: Toasts,
    confirm: SwipeConfirm,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    usage: Signal<SharedUsageBuffer>,
    stores: CardStores,
    /// The filter the panel edits; the model takes it on every rerun.
    filter: Signal<CardQueryBuilder>,
    /// The side the Search card on top enters from after an undo, until the stack says it is in.
    search_entering: Signal<Option<stack::Direction>>,
    /// The same for the maybeboard pile.
    maybeboard_entering: Signal<Option<stack::Direction>>,
    hint_open: Signal<bool>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            if self.mounted.get() || outlives_screen(&effect) {
                self.perform(effect);
            }
        }
    }

    /// Runs `write`, keyed by card when it must reach the server after the card's earlier writes,
    /// and hands its answer to the model, even once the screen has gone.
    fn write(self, key: Option<Uuid>, write: impl Future<Output = Action> + 'static) {
        let mut writes = self.writes;
        {
            let mut held = writes.write();
            held.out = held.out.saturating_add(1);
        }
        let task = async move {
            let action = write.await;
            self.dispatch(action);
            let spent = {
                let mut writes = self.writes;
                let mut held = writes.write();
                held.out = held.out.saturating_sub(1);
                held.gone && held.out == 0
            };
            if spent {
                self.release();
            }
        };
        match key {
            Some(key) => spawn_write_in_order(key, task),
            None => spawn_write(task),
        }
    }

    /// Parks the filter under the live source and the served search stack, then lets the model go
    /// once no write is out.
    fn leave(self) {
        let CardStores {
            mut filters,
            mut stacks,
            ..
        } = self.stores;
        if let Ok(applied) = self.filter.try_peek() {
            filters.write().park(
                scope(self.model.peek().source()),
                self.deck_id,
                applied.clone(),
            );
        }
        if let Some(parked) = self.model.peek().parked() {
            stacks.write().park(self.deck_id, parked);
        }
        let idle = {
            let mut writes = self.writes;
            let mut held = writes.write();
            held.gone = true;
            held.out == 0
        };
        if idle {
            self.release();
        }
    }

    /// Drops the model and its write count.
    fn release(self) {
        self.model.manually_drop();
        self.writes.manually_drop();
    }

    /// The entrance signal for `pile`.
    fn entering(self, pile: Source) -> Signal<Option<stack::Direction>> {
        match pile {
            Source::Search => self.search_entering,
            Source::Maybeboard => self.maybeboard_entering,
        }
    }

    /// Takes back the counts an undone swipe on `pile` made, which left by `from`, while they
    /// still wait to flush; only Search swipes made a signal.
    fn take_back(self, pile: Source, from: stack::Direction) {
        let usage = self.usage.peek();
        usage.take_back_swipe(from.into());
        if pile == Source::Search {
            let card = self
                .model
                .peek()
                .current()
                .and_then(|c| c.scryfall_data.oracle_id);
            usage.take_back_signal(self.deck_id, card, from.into());
        }
    }

    /// Performs one effect, feeding any answer back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        let Self {
            deck_id,
            navigator,
            toasts,
            confirm,
            usage,
            stores,
            mut filter,
            ..
        } = self;
        let CardStores {
            mut filters,
            mut undo,
            ..
        } = stores;
        match effect {
            Effect::OfferHint(hint) => {
                open_and_record_hint(hint, self.session, self.client, self.hint_open);
            }
            Effect::FetchDeck { ticket, deck_id }
            | Effect::RefreshMaybeboard { ticket, deck_id } => {
                self.fetch_deck(ticket, deck_id);
            }
            Effect::Search {
                ticket,
                deck_id,
                query,
            } => self.search(ticket, deck_id, query),
            Effect::LoadMore {
                ticket,
                deck_id,
                query,
            } => self.load_more(ticket, deck_id, query),
            Effect::SkipCard { deck_id, oracle_id } => self.skip_card(deck_id, oracle_id),
            Effect::UnskipCard { deck_id, oracle_id } => self.unskip_card(deck_id, oracle_id),
            Effect::AddCard {
                ticket,
                deck_id,
                card,
                board,
            } => self.add_card(ticket, deck_id, &card, board),
            Effect::DeleteUndoneAdd { deck_id, card_id } => {
                self.delete_undone_add(deck_id, card_id);
            }
            Effect::PromoteCard {
                ticket,
                deck_id,
                card_id,
            } => self.promote_card(ticket, deck_id, card_id),
            Effect::TakeUndo {
                ticket,
                deck_id,
                claim,
            } => {
                let taken = undo.write().take_newest(deck_id, |a| claim.matches(a));
                self.dispatch(Action::Taken { ticket, taken });
            }
            Effect::UndoAdd {
                ticket,
                deck_id,
                card_id,
                ..
            } => self.undo_add(ticket, deck_id, card_id),
            Effect::UndoPromote {
                ticket,
                deck_id,
                card_id,
            } => self.undo_promote(ticket, deck_id, card_id),
            Effect::RecordUndo { deck_id, action } => undo.write().push(deck_id, action),
            Effect::Enter { pile, from } => {
                self.take_back(pile, from);
                self.entering(pile).set(Some(from));
            }
            Effect::StopEnter(pile) => self.entering(pile).set(None),
            Effect::SetFilter(next) => filter.set(next),
            Effect::Rerun => {
                let applied = filter.peek().clone();
                self.dispatch(Action::Filter(applied));
            }
            Effect::ParkFilter { source, filter } => {
                filters.write().park(scope(source), deck_id, filter);
            }
            Effect::EaseImages => reset_image_ease(),
            Effect::PileEnd {
                deck_id,
                kind,
                synergy,
            } => usage.peek().record_pile_end(deck_id, kind, synergy),
            Effect::Navigate(Destination::Previous) | Effect::Replace(Destination::Previous) => {
                navigator.go_back();
            }
            Effect::Navigate(Destination::DeckList) | Effect::Replace(Destination::DeckList) => {
                navigator.replace(Route::DeckList {});
            }
            Effect::Toast(raised) => toast::raise(toasts, &raised),
            Effect::Confirm(said) => confirm_out_loud(confirm, said),
            Effect::Quiet(said) => confirm.quietly_as(&said.text, said.chip),
        }
    }

    /// Fetches the deck, for its context or its maybeboard; a failure toasts.
    fn fetch_deck(self, ticket: Ticket, deck_id: Uuid) {
        let authed = self.authed;
        spawn(async move {
            let deck = authed
                .run("load_deck_context", |c, s| async move {
                    c.fetch_deck(deck_id, &s).await
                })
                .await;
            self.dispatch(match deck {
                Some(deck) => Action::DeckLoaded {
                    ticket,
                    deck: Box::new(deck),
                },
                None => Action::Failed { ticket },
            });
        });
    }

    /// Searches from the top, flushing buffered usage first, which feeds synergy ordering. Ahead
    /// of the deck it is quiet: the deck's own load toasts a failure for both.
    fn search(self, ticket: Ticket, deck_id: Uuid, query: CardQuery) {
        let Self {
            authed,
            session,
            client,
            usage,
            ..
        } = self;
        let quiet = !self.model.peek().is_deck_loaded();
        usage.peek().record_search();
        spawn(async move {
            telemetry::flush_once(usage, session, client).await;
            let call = |c: ZwipeClient, s: Session| async move {
                c.search_deck_cards(deck_id, &query, &s).await
            };
            let reply = if quiet {
                authed.try_run_quiet("search_cards", call).await
            } else {
                authed.try_run("search_cards", call).await
            };
            self.dispatch(match reply {
                Ok(page) => Action::Searched { ticket, page },
                Err(_) => Action::Failed { ticket },
            });
        });
    }

    /// Fetches the next page.
    fn load_more(self, ticket: Ticket, deck_id: Uuid, query: CardQuery) {
        let authed = self.authed;
        self.usage.peek().record_search();
        spawn(async move {
            let reply = authed
                .try_run("load_more", |c, s| async move {
                    c.search_deck_cards(deck_id, &query, &s).await
                })
                .await;
            self.dispatch(match reply {
                Ok(page) => Action::Searched { ticket, page },
                Err(_) => Action::Failed { ticket },
            });
        });
    }

    /// Posts a skip. Quiet: it fires on every left swipe, and the skip already shows.
    fn skip_card(self, deck_id: Uuid, oracle_id: Uuid) {
        let authed = self.authed;
        spawn_write_in_order(oracle_id, async move {
            let _skipped = authed
                .run_quiet("skip_card", |c, s| async move {
                    c.skip_deck_card(deck_id, oracle_id, &s).await
                })
                .await;
        });
    }

    /// Deletes a skip.
    fn unskip_card(self, deck_id: Uuid, oracle_id: Uuid) {
        let authed = self.authed;
        spawn_write_in_order(oracle_id, async move {
            let _unskipped = authed
                .run("undo_skip", |c, s| async move {
                    c.unskip_deck_card(deck_id, oracle_id, &s).await
                })
                .await;
        });
    }

    /// Deletes a card whose add was undone while it was out.
    fn delete_undone_add(self, deck_id: Uuid, card_id: Uuid) {
        let authed = self.authed;
        spawn_write(async move {
            let _deleted = authed
                .run("undo_add", |c, s| async move {
                    c.delete_undone_deck_card(deck_id, card_id, &s).await
                })
                .await;
        });
    }

    /// Creates one copy of `card` on `board`.
    fn add_card(self, ticket: Ticket, deck_id: Uuid, card: &Card, board: Board) {
        let authed = self.authed;
        let request = add_cards::add_request(card, board);
        let op = if board.is_maybeboard() {
            "add_maybeboard"
        } else {
            "add_card"
        };
        let key = WriteKey::add(deck_id, card.scryfall_data.id);
        let sent = request.clone();
        self.write(None, async move {
            let added = authed
                .run_add(op, key, deck_id, &sent, |c, s| async move {
                    c.create_deck_card(deck_id, &request, &s).await
                })
                .await;
            let deck_card = match added {
                Written::Done(deck_card) => Some(deck_card),
                // A lost earlier try added it: the deck holds the row that request made.
                Written::LandedEarlier => write_repeat::landed_deck_card(deck_id, &sent),
                Written::Failed => None,
            };
            match deck_card {
                Some(deck_card) => Action::Added {
                    ticket,
                    deck_card: Box::new(deck_card),
                },
                None => Action::Failed { ticket },
            }
        });
    }

    /// Moves a maybeboard card to the deck.
    fn promote_card(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        let authed = self.authed;
        let request = add_cards::board_request(Board::Deck);
        self.write(Some(card_id), async move {
            let moved = authed
                .run("promote_maybeboard", |c, s| async move {
                    c.update_deck_card(deck_id, card_id, &request, &s).await
                })
                .await;
            match moved {
                Some(_) => Action::Landed { ticket },
                None => Action::Failed { ticket },
            }
        });
    }

    /// Undoes an add: deletes the card.
    fn undo_add(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        self.undo_write(
            ticket,
            card_id,
            async move |client: ZwipeClient, session| {
                client
                    .delete_undone_deck_card(deck_id, card_id, &session)
                    .await
            },
        );
    }

    /// Undoes a move to the deck: sends the card back to the maybeboard.
    fn undo_promote(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        self.undo_write(
            ticket,
            card_id,
            async move |client: ZwipeClient, session| {
                let back = add_cards::board_request(Board::Maybeboard);
                client
                    .update_deck_card(deck_id, card_id, &back, &session)
                    .await
                    .map(|_| ())
            },
        );
    }

    /// An undo's call: refreshes the session, then runs `call`. A refresh that fails toasts and
    /// answers [`Action::NotSent`]; a call that fails toasts the undo's own failure.
    fn undo_write<Fut>(
        self,
        ticket: Ticket,
        card_id: Uuid,
        call: impl FnOnce(ZwipeClient, Session) -> Fut + 'static,
    ) where
        Fut: Future<Output = Result<(), zwipe_client::ClientError>>,
    {
        let Self {
            toasts,
            session,
            client,
            ..
        } = self;
        self.write(Some(card_id), async move {
            let fresh = match ensure_fresh(session, client).await {
                Ok(fresh) => fresh,
                Err(e) => {
                    toasts.error(
                        components::carry_title(&e.to_user_message()),
                        ToastOptions::default(),
                    );
                    return Action::NotSent { ticket };
                }
            };
            let http = client.peek().clone();
            match call(http, fresh).await {
                Ok(()) => Action::Landed { ticket },
                Err(e) => {
                    tracing::warn!("undo failed: {e}");
                    toasts.error(
                        components::carry_title(undo::UNDO_FAILED),
                        ToastOptions::default(),
                    );
                    Action::Failed { ticket }
                }
            }
        });
    }
}

/// Whether `effect` still runs once the screen has gone: what a landing write needs to settle
/// with the undo log and the server. Everything the screen draws or fetches stops with it.
fn outlives_screen(effect: &Effect) -> bool {
    match effect {
        Effect::RecordUndo { .. }
        | Effect::TakeUndo { .. }
        | Effect::DeleteUndoneAdd { .. }
        | Effect::UndoAdd { .. }
        | Effect::UndoPromote { .. } => true,
        Effect::OfferHint(_)
        | Effect::FetchDeck { .. }
        | Effect::RefreshMaybeboard { .. }
        | Effect::Search { .. }
        | Effect::LoadMore { .. }
        | Effect::SkipCard { .. }
        | Effect::UnskipCard { .. }
        | Effect::AddCard { .. }
        | Effect::PromoteCard { .. }
        | Effect::Enter { .. }
        | Effect::StopEnter(_)
        | Effect::SetFilter(_)
        | Effect::Rerun
        | Effect::ParkFilter { .. }
        | Effect::EaseImages
        | Effect::PileEnd { .. }
        | Effect::Navigate(_)
        | Effect::Replace(_)
        | Effect::Toast(_)
        | Effect::Confirm(_)
        | Effect::Quiet(_) => false,
    }
}

/// Confirms a swipe as the user's setting says, in the tone of its toast's kind.
fn confirm_out_loud(confirm: SwipeConfirm, said: Toast) {
    match (said.kind, said.chip) {
        (ToastKind::Success, Some(chip)) => confirm.success_as(said.text, chip),
        (ToastKind::Success, None) => confirm.success(said.text),
        (ToastKind::Info | ToastKind::Warning | ToastKind::Error, _) => confirm.info(said.text),
    }
}

/// The filter store scope each source remembers its filter under.
fn scope(source: Source) -> FilterScope {
    match source {
        Source::Search => FilterScope::AddSearch,
        Source::Maybeboard => FilterScope::AddMaybeboard,
    }
}

/// The Add cards screen for `deck_id`, mounted afresh for each deck.
///
/// Back or Forward between two decks' Add keeps the route and changes only `deck_id`. Keyed on
/// the deck, the second deck gets a screen and a model of its own; the first parks its stack as
/// it goes.
#[component]
pub fn AddDeckCard(deck_id: Uuid) -> Element {
    // A key remounts only in a list, so the one screen is a list of one.
    rsx! {
        for deck_id in [deck_id] {
            AddDeckCardFor { key: "{deck_id}", deck_id }
        }
    }
}

/// [`AddDeckCard`] for one deck: every hook in it belongs to `deck_id`.
#[component]
fn AddDeckCardFor(deck_id: Uuid) -> Element {
    telemetry::use_telemetry_screen(Screen::Deck(DeckScreen::CardAdd));
    let stores: CardStores = use_context();
    let restored = use_hook(|| {
        stores
            .filters
            .peek()
            .restore(FilterScope::AddSearch, deck_id)
    });
    let filter = use_signal(|| restored.clone().unwrap_or_default());
    let usage = telemetry::use_usage();
    let driver = Driver {
        model: use_root_signal(State::new),
        writes: use_root_signal(Writes::default),
        mounted: use_mounted(),
        deck_id,
        navigator: use_navigator(),
        toasts: use_toast(),
        confirm: use_swipe_confirm("add"),
        authed: use_authed(),
        session: use_context(),
        client: use_context(),
        usage,
        stores,
        filter,
        search_entering: use_signal(|| None),
        maybeboard_entering: use_signal(|| None),
        hint_open: use_signal(|| false),
    };
    use_hook(move || {
        let mut stacks = stores.stacks;
        let parked = stacks.write().take(deck_id).map(Box::new);
        driver.dispatch(Action::Load {
            deck_id,
            filter: restored,
            parked,
        });
    });
    use_drop(move || driver.leave());
    // A load that failed offline goes again once the connection is back.
    use_back_online(Callback::new(move |()| driver.dispatch(Action::Retry)));

    let mut show_details = use_signal(|| false);
    let eye = use_details_eye(show_details, Surface::Window);
    // The face each card shows, the front where it has none: its stack image,
    // its pane and its drawer show it, and Flip, the image's flip and `v`
    // turn it.
    let mut faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let handed = try_use_context::<PrintingsFace>();
    let mut printing_open = use_signal(|| false);
    let mut filter_open = use_signal(|| false);
    let mut hint_open = driver.hint_open;
    let control = use_swipe_control();
    // The live pile's swipes and keys, for the stack, the dock and the shortcuts sheet (Shift+H)
    // alike: the maybeboard pile has no up swipe, no Printings and no Synergy, and Synergy needs
    // a commander.
    let (takes_up, on_search, shows_synergy) = {
        let state = driver.model.read();
        (
            state.takes_up(),
            state.source() == Source::Search,
            state.shows_synergy(),
        )
    };
    let pile_labels = SwipeLabels {
        synergy: shows_synergy,
        printings: on_search,
        ..ADD_LABELS
    };
    let (allowed, labels) = if takes_up {
        (ALL_SWIPES.to_vec(), pile_labels)
    } else {
        (MAYBEBOARD_SWIPES.to_vec(), pile_labels.without_up())
    };
    use_offer_shortcuts(ShortcutsScreen::Swipe(labels));

    // A new pile stays behind the ghost until its top card's image shows, or
    // until the fallback, so a stalled image never hides it.
    let revealing = driver.model.read().revealing();
    use_effect(use_reactive!(|revealing| {
        if let Some(ticket) = revealing {
            spawn(async move {
                timer::sleep(PILE_REVEAL_FALLBACK).await;
                driver.dispatch(Action::TopShown { ticket });
            });
        }
    }));

    let model = driver.model;
    let card_on_top = move || model.peek().current().is_some();
    use_swipe_keys_or_undo(
        control,
        ALL_SWIPES.to_vec(),
        Callback::new(move |()| card_on_top()),
        Callback::new(move |()| driver.dispatch(Action::Undo)),
    );
    use_undo_key(Callback::new(move |()| driver.dispatch(Action::Undo)));
    // Synergy on or off, from its dock button or `s`: only where the button shows.
    let toggle_synergy = move || {
        if model.peek().shows_synergy() {
            driver.dispatch(Action::ToggleSynergy);
        }
    };
    let send_to = try_use_context::<components::SendTo>();
    // The swipe screen's letter keys, each the same action as its dock
    // button; the swipes come through the swipe keys above. `v` also turns
    // the card from its open details drawer.
    use_page_keys_through(
        DETAILS_DRAWER_CLASS,
        &THROUGH_DRAWER_KEYS,
        Callback::new(
            move |key: String| match shortcuts::swipe_screen_shortcut(&key) {
                Some(Shortcut::Printings) => {
                    let card = model.peek().printing_card().map(|c| c.scryfall_data.id);
                    if let Some(id) = card {
                        open_on_shown_face(handed, faces, id, printing_open);
                    }
                }
                // As the details' Send to, on either pile.
                Some(Shortcut::SendTo) => {
                    let card = model.peek().current().cloned();
                    if let (Some(send_to), Some(card)) = (send_to, card) {
                        send_to.open_for(card);
                    }
                }
                // As the eye button, which is off while no card shows.
                Some(Shortcut::Details) => {
                    if card_on_top() {
                        eye.press();
                    }
                }
                Some(Shortcut::Image) => control.lift(),
                Some(Shortcut::Flip) => {
                    let Some(card) = model.peek().current().cloned() else {
                        return;
                    };
                    let id = card.scryfall_data.id;
                    let face = faces.peek().get(&id).copied().unwrap_or(0);
                    match next_card_face(&card, face) {
                        Some(next) => {
                            faces.write().insert(id, next);
                        }
                        // A meld half: the stack card's Meld.
                        None => swipe_stack::flip_top_card(),
                    }
                }
                Some(Shortcut::Filter) => filter_open.set(true),
                Some(Shortcut::FilterByName) => components::open_at_name(filter_open),
                Some(Shortcut::Refresh) => driver.dispatch(Action::Refresh),
                Some(Shortcut::Synergy) => toggle_synergy(),
                Some(Shortcut::Swipe(_)) | None => {}
            },
        ),
    );

    // A committed swipe: telemetry first, then the model.
    let on_swipe = move |(swipe, card): (Swipe, Card)| {
        usage.peek().record_swipe(swipe.into());
        let side = swipe.exit();
        if side.is_some() && model.peek().source() == Source::Search {
            usage
                .peek()
                .record_signal(deck_id, card.scryfall_data.oracle_id, swipe.into());
        }
        driver.dispatch(side.map_or(Action::Undo, Action::Swipe));
    };

    let state = model.read();
    let at = state.source();
    let pile = state.pile();
    let current = state.current().cloned();
    let next = state.next().cloned();
    let has_current = current.is_some();
    let window = state.window().to_vec();
    let ctx = state.context();
    let dot = state.shows_dot(&filter.read());
    let synergy_on = filter.read().synergy();
    let deck_loading = !state.is_deck_loaded();
    // Until a card shows the stats and details hold their ghosts, so the page keeps its layout:
    // while the deck or a pile loads, and past the pile's last card.
    let panes_ghost =
        matches!(pile, Pile::Loading | Pile::End) || (deck_loading && !state.load_failed());
    let panel_config = SheetConfig {
        show_format: true,
        validate: state.validates_apply(),
        deck_format: state.sheet_deck_format(),
        reset: match at {
            Source::Search => ResetRule::AddSearch(ctx),
            Source::Maybeboard => ResetRule::AddMaybeboard,
        },
        ..SheetConfig::default()
    };
    let ghost_note = state.ghost_note();
    let ghost_detail = state.ghost_synergy_note();
    let end_spans = state.end_spans();
    let load_failed = state.load_failed();
    let shows_synergy = state.shows_synergy();
    let can_undo = state.can_undo();
    let fill = state.fill();
    drop(state);
    let entering = driver.entering(at)();
    let buttons = labels.buttons();
    // From the full header up the title sits on the line over the card.
    let titled = use_min_width(FULL_NAV_PX);

    rsx! {
        ScreenFrame {
            title: add_cards::TITLE,
            on_hint: move |()| hint_open.set(true),
            div { class: "screen-content card-swipe content-enter web-cards-swipe {eye.body_class()}",
                if !titled() {
                    SwipeScreenChips { title: add_cards::TITLE, tone: Role::Success, confirm: None }
                }
                div { class: "web-cards-swipe-main",
                    div { class: "form-container",
                        // From, then the chip naming the current source, on
                        // their own line above the card; a tap switches to
                        // the other.
                        SwipeSourceRow {
                            title: add_cards::TITLE,
                            tone: Role::Success,
                            titled: titled(),
                            confirm: driver.confirm,
                            at_end: current.is_none(),
                            Chip {
                                selected: true,
                                onclick: move |_| {
                                    let source = at.toggled();
                                    let remembered = stores.filters.peek().restore(scope(source), deck_id);
                                    driver.dispatch(Action::PickSource { source, remembered });
                                },
                                "{at.label()}"
                            }
                        }
                        if pile == Pile::Cards || revealing.is_some() {
                            // While the pile reveals, the stack holds its own
                            // ghost, in the top card's box, and loads its
                            // images hidden; after, it holds the ghost until
                            // the top card's image is in and painted.
                            div { class: if revealing.is_some() { "swipe-reveal revealing" } else { "swipe-reveal" },
                                SwipeStack {
                                    cards: window,
                                    allowed,
                                    control,
                                    entering,
                                    on_entered: move |()| driver.entering(at).set(None),
                                    on_swipe,
                                    on_top_shown: move |()| {
                                        if let Some(ticket) = revealing {
                                            driver.dispatch(Action::TopShown { ticket });
                                        }
                                    },
                                    ghost: true,
                                    hold: revealing.is_some(),
                                    faces,
                                }
                            }
                        } else if pile == Pile::End {
                            PileEnd { on_back: move |()| driver.dispatch(Action::Undo), CardGhost { spans: end_spans } }
                        } else if pile == Pile::Loading {
                            CardGhost {}
                        } else if load_failed {
                            LoadFailed { message: add_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                        } else {
                            CardGhost { note: ghost_note.map(str::to_owned), detail: ghost_detail.map(str::to_owned), spans: end_spans }
                        }
                    }
                }
                SwipeStats { card: current.clone(), next, loading: panes_ghost }
                SwipeDetails {
                    card: current.clone(),
                    faces,
                    on_image: move |()| control.lift(),
                    on_printings: (at == Source::Search).then(|| EventHandler::new(move |()| printing_open.set(true))),
                    loading: panes_ghost,
                }
            }
            // The bottom row: the action dock (synergy, filter, refresh, card
            // details, the deck's count) at the right. Back is the header's
            // arrow.
            div { class: "swipe-bottom-row",
                SwipeDock {
                    control,
                    buttons,
                    card_on_top: has_current,
                    can_undo,
                    on_undo: move |()| driver.dispatch(Action::Undo),
                    div { class: "action-dock",
                        // Synergy on or off: constrains the stack to the commander's
                        // synergy pool, then sorts within it. Lit while on. Until the
                        // deck lands its slot ghosts, so the dock doesn't widen.
                        if at == Source::Search && deck_loading {
                            DockButtonGhost {}
                        } else if shows_synergy {
                            button {
                                class: if synergy_on { "action-dock-btn action-dock-on" } else { "action-dock-btn" },
                                "aria-label": add_cards::SYNERGY,
                                "aria-pressed": "{synergy_on}",
                                onclick: move |_| toggle_synergy(),
                                BoltIcon {}
                            }
                        }
                        DockFilter {
                            label: add_cards::FILTER,
                            dot,
                            onclick: move |()| filter_open.set(true),
                        }
                        button {
                            class: "action-dock-btn",
                            "aria-label": add_cards::REFRESH,
                            onclick: move |_| driver.dispatch(Action::Refresh),
                            DockIcon { path: REFRESH }
                        }
                        DockEye { eye, disabled: !has_current }
                        if let Some(fill) = fill {
                            DockCount { fill }
                        } else if deck_loading {
                            DockCountGhost {}
                        }
                    }
                }
            }
        }
        if let Some(card) = current {
            {
                let id = card.scryfall_data.id;
                let face = faces.read().get(&id).copied().unwrap_or(0);
                let on_face_change = move |next: usize| {
                    faces.write().insert(id, next);
                };
                rsx! {
                    SheetFrame { wide: SheetWide::Modal,
                        if at == Source::Search {
                            CardDetailsSheet {
                                on_image: move |_| control.lift(),
                                open: show_details,
                                card: card.clone(),
                                on_printings: move |()| printing_open.set(true),
                                face,
                                on_face_change,
                            }
                        } else {
                            CardDetailsSheet {
                                on_image: move |_| control.lift(),
                                open: show_details,
                                card: card.clone(),
                                face,
                                on_face_change,
                            }
                        }
                    }
                }
            }
            if at == Source::Search {
                PrintingSheet {
                    key: "{card.scryfall_data.id}",
                    card,
                    open: printing_open,
                    saved_message: add_cards::PRINTING_SWAPPED,
                    on_save: move |picked: Card| {
                        driver.dispatch(Action::SwapPrinting(Box::new(picked)));
                        show_details.set(false);
                    },
                }
            }
        }
        // The panel follows a source switch itself, keeping an edited draft over the new filter.
        CardFilterPanel {
            open: filter_open,
            filter,
            config: panel_config,
            on_apply: move |applied: CardQueryBuilder| {
                let mut filter = filter;
                filter.set(applied.clone());
                driver.dispatch(Action::Filter(applied));
            },
        }
        OneTimeHintDialog { hint: OneTimeHint::AddDeckCards, open: hint_open }
    }
}
