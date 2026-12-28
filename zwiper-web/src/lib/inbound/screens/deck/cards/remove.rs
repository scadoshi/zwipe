//! Remove cards: swipe through the deck's cards to trim it.
//!
//! What the screen knows and does is `zwipe_ui::screens::remove_cards`, the app's model too; this
//! file draws its state, performs its effects and keeps the keys, the columns and the drawers.
//! Right removes every copy, left keeps the card, up moves it between the main deck and the
//! maybeboard, down undoes, by drag, the arrow keys or the four buttons under the card. From picks
//! which board is trimmed. Ctrl+Z also undoes, F flips, P opens the printings to look at and R is
//! `Refresh`.

use std::collections::HashMap;
use std::future::Future;

use components::icons::{DockIcon, REFRESH};
use components::keys::{use_page_keys_through, use_undo_key};
use components::swipe_stack::{
    Swipe, SwipeDock, SwipeStack, use_swipe_control, use_swipe_keys_or_undo,
};
use components::{
    CardGhost, DeckDrawerSheet, DeckOpener, DockButtonGhost, DockEye, DockFilter, FromRow,
    MeldSource, Mounted, PrintingsFace, RootModel, ScreenLoadFailed, open_on_shown_face,
    share_face, turn_face, use_back_online, use_details_eye, use_mounted,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{ToastOptions, Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::deck::Board;
use zwipe_core::http::contracts::deck_card::{HttpCreateDeckCard, HttpPatchDeckCard};
use zwipe_ui::filter::draft::{self, SheetConfig};
use zwipe_ui::filter::picker::Sources;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::deck_cards;
use zwipe_ui::screens::printing_sheet::PrintingsMode;
use zwipe_ui::screens::remove_cards::{
    self, Action, BoardFilter, Destination, Effect, State, Status,
};
use zwipe_ui::stack;
use zwipe_ui::stores::filters::FilterScope;
use zwipe_ui::stores::undo;
use zwipe_ui::telemetry::SharedUsageBuffer;
use zwipe_ui::telemetry::vocabulary::{DeckScreen, Screen};
use zwipe_ui::write_repeat::WriteKey;

use super::{SwipeDeckDrawer, SwipeDetails, confirm_out_loud, use_deck_drawer_place};
use crate::inbound::card_filter::CardFilterPanel;
use crate::inbound::card_stores::CardStores;
use crate::inbound::cards::card_info::{
    CardDetailsSheet, DETAILS_DRAWER_CLASS, THROUGH_DRAWER_KEYS,
};
use crate::inbound::cards::printing_sheet::PrintingSheet;
use crate::inbound::cards::swipe_confirm::{SwipeConfirm, use_swipe_confirm};
use crate::inbound::cards::swipe_screen::{SwipeBottomRow, SwipeScreenBody};
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, open_and_record_hint};
use crate::inbound::chrome::shortcuts::{self, REMOVE_LABELS, Shortcut, ShortcutsScreen};
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::screens::not_found::{DeckMissing, deck_missing};
use crate::inbound::session::ensure_fresh::ensure_fresh;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;

/// The swipe directions Remove takes.
const ALL_SWIPES: [Swipe; 4] = [Swipe::Left, Swipe::Right, Swipe::Up, Swipe::Down];

/// The screen's model with the handles that perform its effects. `Copy`, so every handler and
/// task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    root: RootModel<State>,
    /// Whether this screen is still up: once it goes, only the effects a landing write needs run.
    mounted: Mounted,
    navigator: Navigator,
    toasts: Toasts,
    confirm: SwipeConfirm,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    usage: Signal<SharedUsageBuffer>,
    stores: CardStores,
    /// The side the card on top enters from after an undo, until the stack says it is in.
    entering: Signal<Option<stack::Direction>>,
    hint_open: Signal<bool>,
    /// Whether the server has no such deck, which the screen then says in place of the swipes.
    missing: Signal<bool>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.root.model;
        let effects = model.write().update(action);
        for effect in effects {
            if self.mounted.get() || effect.outlives_screen() {
                self.perform(effect);
            }
        }
    }

    /// Runs `write` and hands its answer to the model, even once the screen has gone; keyed by
    /// deck and card so a card's writes reach the server in order.
    fn write(self, deck_id: Uuid, card_id: Uuid, write: impl Future<Output = Action> + 'static) {
        self.root.write(Some((deck_id, card_id)), async move {
            self.dispatch(write.await);
        });
    }

    /// Performs one effect, feeding any answer back through [`Self::dispatch`].
    #[expect(
        clippy::too_many_lines,
        reason = "a flat dispatch with one short arm per effect; the work lives in the methods it calls"
    )]
    fn perform(self, effect: Effect) {
        let Self {
            navigator,
            toasts,
            confirm,
            usage,
            stores,
            mut entering,
            ..
        } = self;
        let mut undo = stores.undo;
        match effect {
            Effect::OfferHint(hint) => {
                open_and_record_hint(hint, self.session, self.client, self.hint_open);
            }
            Effect::FetchDeck { ticket, deck_id } => self.fetch_deck(ticket, deck_id),
            Effect::DeleteDeckCard {
                ticket,
                deck_id,
                card_id,
            } => self.delete_card(ticket, deck_id, card_id),
            Effect::MoveDeckCard {
                ticket,
                deck_id,
                card_id,
                to,
            } => self.move_card(ticket, deck_id, card_id, to),
            Effect::TakeUndo {
                ticket,
                deck_id,
                claim,
            } => {
                let taken = undo.write().take_newest(deck_id, |a| claim.matches(a));
                self.dispatch(Action::Taken { ticket, taken });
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
                self.restore_card(ticket, deck_id, card.scryfall_data.id, request);
            }
            Effect::RestoreBoard {
                ticket,
                deck_id,
                card_id,
                board,
            } => self.patch(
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
                if let Some((deck_id, oracle_id)) = self.root.model.peek().undone_removal(side) {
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
            Effect::Confirm(said) => confirm_out_loud(confirm, &said),
            Effect::Quiet(said) => confirm.say_as(&said.text, said.chip),
        }
    }

    /// Deletes the card from the deck.
    fn delete_card(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid) {
        let authed = self.authed;
        let failed = self
            .card_name(card_id)
            .map(|name| remove_cards::remove_failed(&name));
        self.write(deck_id, card_id, async move {
            // A lost earlier try that removed it reads as removed.
            let deleted = authed
                .run_write_named(
                    "remove_card",
                    WriteKey::remove_card(deck_id, card_id),
                    failed.as_deref(),
                    |c, s| async move { c.delete_deck_card(deck_id, card_id, &s).await },
                )
                .await
                .or_landed(|| ());
            landed_or_failed(ticket, deleted.is_some())
        });
    }

    /// Moves the card to the board `to`.
    fn move_card(self, ticket: Ticket, deck_id: Uuid, card_id: Uuid, to: Board) {
        let authed = self.authed;
        let failed = self
            .card_name(card_id)
            .map(|name| deck_cards::move_failed(&name, to));
        self.write(deck_id, card_id, async move {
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
        self.root.model.peek().card_name(card_id).map(str::to_owned)
    }

    /// Undoes a remove: creates the card again as `request` has it.
    fn restore_card(
        self,
        ticket: Ticket,
        deck_id: Uuid,
        card_id: Uuid,
        request: HttpCreateDeckCard,
    ) {
        self.undo_write(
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
    fn fetch_deck(self, ticket: Ticket, deck_id: Uuid) {
        let authed = self.authed;
        let mut missing = self.missing;
        // The page says a load failed. A deck already on it stays there, so a refresh toasts.
        let said = if self.root.model.peek().status() == Status::Loading {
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
            let deck = authed
                .try_run_on_page("load_deck", said, |c, s| async move {
                    c.fetch_deck(deck_id, &s).await
                })
                .await;
            self.dispatch(match deck {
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
        });
    }

    /// Patches the card back as an undo left it: its board, or its star or flag. A failure toasts
    /// `failed`, or the server's word without one.
    fn patch(
        self,
        ticket: Ticket,
        deck_id: Uuid,
        card_id: Uuid,
        request: HttpPatchDeckCard,
        failed: Option<&'static str>,
    ) {
        self.undo_write(ticket, (deck_id, card_id), failed, async move |c, s| {
            c.update_deck_card(deck_id, card_id, &request, &s)
                .await
                .map(|_| Action::Landed { ticket })
        });
    }

    /// An undo's call: refreshes the session, then runs `call`. A refresh that fails toasts and
    /// stops the card's entrance; a call that fails toasts `failed`, or the server's word.
    fn undo_write<Fut>(
        self,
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
        self.write(deck_id, card_id, async move {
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

/// The Remove cards screen for `deck_id`, mounted afresh for each deck.
///
/// Back or Forward between two decks' Remove keeps the route and changes only `deck_id`. Keyed
/// on the deck, the second deck gets a screen and a model of its own.
#[component]
pub fn RemoveDeckCard(deck_id: Uuid) -> Element {
    rsx! {
        components::Remount { id: "{deck_id}", RemoveDeckCardFor { deck_id } }
    }
}

/// [`RemoveDeckCard`] for one deck: every hook in it belongs to `deck_id`.
#[component]
fn RemoveDeckCardFor(deck_id: Uuid) -> Element {
    telemetry::use_telemetry_screen(Screen::Deck(DeckScreen::CardRemove));
    let stores: CardStores = use_context();
    let mut filter = use_signal(|| {
        stores
            .filters
            .peek()
            .restore(FilterScope::Remove, deck_id)
            .unwrap_or_default()
    });
    let usage = telemetry::use_usage();
    let driver = Driver {
        root: RootModel::use_new(State::new),
        mounted: use_mounted(),
        navigator: use_navigator(),
        toasts: use_toast(),
        confirm: use_swipe_confirm("remove"),
        authed: use_authed(),
        session: use_context(),
        client: use_context(),
        usage,
        stores,
        entering: use_signal(|| None),
        hint_open: use_signal(|| false),
        missing: use_signal(|| false),
    };
    use_back_online(Callback::new(move |()| driver.dispatch(Action::Online)));
    let model = driver.root.model;
    let confirm = driver.confirm;
    // Loads the deck and comes back to the place this deck's Remove was left under the same
    // filter, its last word in the chip; leaving parks the filter and the place again.
    use_hook(move || {
        let applied = filter.peek().clone();
        let mut parking = stores.remove_parking;
        let parked = parking.write().take(deck_id, &applied);
        driver.dispatch(Action::Load {
            deck_id,
            filter: applied,
        });
        if let Some(parked) = parked {
            if let Some(word) = parked.last.clone() {
                confirm.say_again(word);
            }
            driver.dispatch(Action::Resume(Box::new(parked)));
        }
    });
    // The filter is parked as it changes, so a reload finds it.
    use_effect(move || {
        let applied = filter.read().clone();
        let mut filters = stores.filters;
        filters.write().park(FilterScope::Remove, deck_id, applied);
    });
    use_drop(move || {
        let CardStores {
            mut filters,
            mut remove_parking,
            ..
        } = stores;
        if let Ok(applied) = filter.try_peek() {
            filters
                .write()
                .park(FilterScope::Remove, deck_id, applied.clone());
        }
        let mut place = model.peek().parked();
        if let Some(place) = place.as_mut() {
            place.last = confirm.last();
        }
        remove_parking.write().park(deck_id, place);
        driver.root.leave();
    });

    let show_details = use_signal(|| false);
    let eye = use_details_eye(show_details);
    // The face each card shows, the front where it has none: its stack image, its docked details
    // and its drawer show it, and Flip and `v` turn it.
    let faces: Signal<HashMap<Uuid, usize>> = use_signal(HashMap::new);
    let handed = try_use_context::<PrintingsFace>();
    let melds = try_use_context::<MeldSource>();
    let mut printing_open = use_signal(|| false);
    let mut filter_open = use_signal(|| false);
    let mut hint_open = driver.hint_open;
    let mut entering = driver.entering;
    let control = use_swipe_control();
    // A swipe screen: Shift+H opens the shortcuts sheet here.
    use_offer_shortcuts(ShortcutsScreen::Swipe(REMOVE_LABELS));

    let card_on_top = move || model.peek().current().is_some();
    let undo = move || driver.dispatch(Action::Undo);
    let refresh = move || {
        let mut entering = entering;
        // Refresh rewinds the stack, which ends any entrance.
        entering.set(None);
        driver.dispatch(Action::Refresh);
    };
    use_swipe_keys_or_undo(
        control,
        ALL_SWIPES.to_vec(),
        Callback::new(move |()| card_on_top()),
        Callback::new(move |()| undo()),
    );
    use_undo_key(Callback::new(move |()| undo()));
    let send_to = try_use_context::<components::SendTo>();
    // The swipe screen's letter keys, each the same action as its dock
    // button; Remove has no Synergy, so `s` does nothing here. The card keys also reach it
    // from the open details drawer.
    use_page_keys_through(
        DETAILS_DRAWER_CLASS,
        &THROUGH_DRAWER_KEYS,
        Callback::new(
            move |key: String| match shortcuts::swipe_screen_shortcut(&key) {
                Some(Shortcut::Printings) => {
                    if let Some(card) = model.peek().current() {
                        open_on_shown_face(handed, faces, card.scryfall_data.id, printing_open);
                    }
                }
                Some(Shortcut::SendTo) => {
                    let top = model.peek().current().cloned();
                    if let (Some(send_to), Some(card)) = (send_to, top) {
                        send_to.open_for(card);
                    }
                }
                Some(Shortcut::Details) => {
                    if card_on_top() {
                        eye.press();
                    }
                }
                Some(Shortcut::Image) => control.lift(),
                Some(Shortcut::Flip) => {
                    if let Some(card) = model.peek().current() {
                        turn_face(faces, card, melds);
                    }
                }
                Some(Shortcut::Filter) => filter_open.set(true),
                Some(Shortcut::FilterByName) => components::open_at_name(filter_open),
                Some(Shortcut::Refresh) => refresh(),
                Some(Shortcut::Synergy | Shortcut::Swipe(_)) | None => {}
            },
        ),
    );

    // A committed swipe: telemetry first, then the model.
    let on_swipe = move |(swipe, card): (Swipe, Card)| {
        usage.peek().record_swipe(swipe.into());
        let action = match swipe {
            Swipe::Left => Action::Keep,
            Swipe::Right => {
                usage
                    .peek()
                    .record_removal(deck_id, card.scryfall_data.oracle_id);
                Action::Remove
            }
            Swipe::Up => Action::Move,
            Swipe::Down => Action::Undo,
        };
        driver.dispatch(action);
    };

    let (deck_column, deck_open) = use_deck_drawer_place();
    let deck_drawer = use_memo(move || model.read().drawer());
    let state = model.read();
    let current = state.current().cloned();
    let next = state.next().cloned();
    let window = state.window().to_vec();
    let view = state.board();
    let loading = state.status() == Status::Loading;
    let failed = state.status() == Status::Failed;
    let empty_note = state.empty_note();
    let can_undo = state.can_undo();
    let sources = Sources::deck(
        &state
            .entries()
            .iter()
            .map(|e| e.card.clone())
            .collect::<Vec<_>>(),
    );
    drop(state);
    let dot = zwipe_ui::filter::shows_dot(&filter.read());
    let filter_on = !filter.read().is_empty();
    let mut apply_filter = move |applied: CardQueryBuilder| {
        filter.set(applied.clone());
        driver.dispatch(Action::Filter(applied));
    };
    let fill = deck_drawer.read().as_ref().and_then(|d| d.fill);
    if (driver.missing)() {
        return rsx! {
            DeckMissing {}
        };
    }

    rsx! {
        ScreenFrame {
            title: remove_cards::TITLE,
            titled: deck_column && !failed,
            on_hint: move |()| hint_open.set(true),
            if failed {
                div { class: "screen-content",
                    ScreenLoadFailed { message: deck_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                }
            } else {
                SwipeScreenBody {
                    // From and a chip per board on their own line above the card, the current one
                    // picked.
                    top: rsx! {
                        FromRow {
                            picked: view,
                            on_pick: move |board: BoardFilter| driver.dispatch(Action::PickBoard(board)),
                            said: confirm.said(),
                            // The last card's Removed or Moved shows beside the empty card's own line.
                            at_end: false,
                            loading,
                        }
                    },
                    card: rsx! {
                        if current.is_some() {
                            SwipeStack {
                                cards: window,
                                allowed: ALL_SWIPES.to_vec(),
                                control,
                                entering: entering(),
                                on_entered: move |()| entering.set(None),
                                on_swipe,
                                faces,
                                ghost: true,
                            }
                        } else {
                            // Why there is no card, inside the card's own box, as Add says it.
                            CardGhost { note: empty_note.map(str::to_owned) }
                        }
                    },
                    if deck_column {
                        SwipeDeckDrawer { drawer: deck_drawer }
                    }
                    SwipeDetails {
                        card: current.clone(),
                        next,
                        loading,
                        on_printings: move |()| printing_open.set(true),
                        on_image: move |()| control.lift(),
                        faces: Some(faces),
                    }
                }
                // The bottom row: the action dock (filter, refresh, card details)
                // at the right. Back is the header's arrow.
                SwipeBottomRow {
                    SwipeDock {
                        control,
                        buttons: REMOVE_LABELS.buttons(),
                        right_tone: REMOVE_LABELS.right_tone,
                        card_on_top: current.is_some(),
                        can_undo,
                        ghost: loading,
                        on_undo: move |()| undo(),
                        div { class: "action-dock",
                            DockFilter {
                                label: remove_cards::FILTER,
                                dot,
                                active: filter_on,
                                ghost: loading,
                                onclick: move |()| filter_open.set(true),
                                on_reset: move |()| {
                                    let blank = draft::plain_reset(&filter.peek());
                                    apply_filter(blank);
                                },
                            }
                            if loading {
                                DockButtonGhost {}
                            } else {
                                button {
                                    class: "action-dock-btn",
                                    "aria-label": remove_cards::REFRESH,
                                    onclick: move |_| refresh(),
                                    DockIcon { path: REFRESH }
                                }
                            }
                            DockEye { eye, disabled: current.is_none(), ghost: loading }
                            if !deck_column {
                                DeckOpener { fill, loading, open: deck_open }
                            }
                        }
                    }
                }
            }
        }
        if let Some(card) = current {
            CardDetailsSheet {
                on_image: move |_| control.lift(),
                open: show_details,
                card: card.clone(),
                on_printings: move |()| printing_open.set(true),
                face: faces.read().get(&card.scryfall_data.id).copied().unwrap_or(0),
                on_face_change: share_face(Some(faces), card.scryfall_data.id),
            }
            PrintingSheet {
                card,
                open: printing_open,
                mode: PrintingsMode::View,
            }
        }
        CardFilterPanel {
            open: filter_open,
            filter,
            config: SheetConfig {
                show_format: true,
                sources,
                ..SheetConfig::default()
            },
            on_apply: apply_filter,
        }
        if !deck_column {
            DeckDrawerSheet { open: deck_open, drawer: deck_drawer }
        }
        OneTimeHintDialog { hint: OneTimeHint::RemoveDeckCards, open: hint_open }
    }
}
