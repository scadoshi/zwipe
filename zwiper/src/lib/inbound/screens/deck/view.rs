//! The view deck screen: a deck's profile, sections and charts.
//!
//! What the screen knows and does is `zwipe_ui::screens::deck_view`; this
//! file draws its state and performs its effects.

use std::collections::HashSet;

use ::components::screen_return::{ScreenReturns, use_screen_returns};
use components::icons::EditIcon;
use components::{
    DeckFacts, DeckFold, DeckHead, DeckMoreActions, DeckStats, DeckTargetsDrawer, DeckViewSwitch,
    HeldConfirmDialog, LoadFailed, MoreMenu, Mounted, OverlayWait, RootModel, ScreenHint,
    ScreenLoadFailed, ScreenTitle, StoreDialog, TOAST_NORMAL, Targets, TargetsSave, ToastOptions,
    Toasts, use_back_online, use_layer_presence, use_mounted, use_overlay_back_action,
    use_overlay_wait, use_targets_editor, use_toast,
};
use dioxus::core::{Runtime, current_scope_id};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::{Deck, TargetKind};
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::deck::HttpCloneDeck;
use zwipe_core::http::contracts::deck_card::HttpPatchDeckCard;
use zwipe_ui::deck::command_zone::Slot;
use zwipe_ui::deck::targets;
use zwipe_ui::deck::view::{DeckView, StatsProfile};
use zwipe_ui::generation::Ticket;
use zwipe_ui::hint::one_time;
use zwipe_ui::screens::deck_cards;
use zwipe_ui::screens::deck_view::{
    self, Action, Destination, Dialog, Drawer, Effect, MoreItem, Section, State,
};
use zwipe_ui::write_repeat::{Unconfirmed, Verdict, WriteKey};
use zwipe_ui::{buy, toast};

use super::card::components::undo_log::UndoStore;
use super::components::budget_pick::BudgetPicks;
use super::components::clone_deck_dialog::CloneDeckDialog;
use super::components::deck_warnings::DeckWarnings;
use super::components::more_buttons::{DeckDialogs, MoreButtons, use_deck_dialogs};
use super::components::tune::{TuneDockButton, TuneDockPopup, use_tune_dock};
use super::export::ExportDeckDrawer;
use super::import::ImportDeckDrawer;
use super::missing_deck;
use crate::inbound::components::auth::authed::{Authed, answer_of, use_authed};
use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::hint_dialog::OneTimeHintDialog;
use crate::inbound::components::navigation::back_handler;
use crate::inbound::components::navigation::deck_opener::DeckOpener;
use crate::inbound::components::navigation::menu::use_own_menu;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::flush_loop;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen, component, screen};
use crate::inbound::components::{hint_dialog, ui_toast};
use crate::inbound::router::Router;
use crate::inbound::screens::deck::card::view::View as CardsScreen;
use crate::inbound::screens::oracle_tag_examples::OracleTagExamples;
use crate::outbound::clipboard;

/// Whether the page says a failure itself, so it raises no toast.
type SaidOnPage = fn(&ClientError) -> bool;

/// Which failures of the profile's fetch raise no toast, since the page says them: any but a gone
/// deck, which leaves for the deck list. A profile already `shown` stays on the page, so a refresh
/// of it that fails always toasts.
fn profile_failure_said(shown: bool) -> SaidOnPage {
    if shown {
        |_| false
    } else {
        |e| !e.is_deck_gone()
    }
}

/// [`profile_failure_said`] for the fetch of the deck's cards beside it: the page says
/// every failure of the first load but a gone deck ([`cards_toast_gone`]). When both refreshes
/// fail their toasts say the same, and the toaster shows one.
fn cards_failure_said(shown: bool) -> SaidOnPage {
    if shown { |_| false } else { |_| true }
}

/// Whether the first load of the deck's cards toasts `e` itself: a gone deck, whose answer leaves
/// for the deck list and takes the profile's fetch, and its toast, with it.
fn cards_toast_gone(shown: bool, e: &ClientError) -> bool {
    !shown && e.is_deck_gone()
}

/// The deck and commander card the deck view last showed, kept above the router so a return to
/// the same deck, as from Edit deck, shows its head and chips at once while the refetch is out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ShownDeck {
    deck: Deck,
    commander: Option<Card>,
}

impl ShownDeck {
    /// The deck's id and its share link.
    fn link(&self) -> (Uuid, Option<Uuid>) {
        let profile = &self.deck.deck_profile;
        (profile.id, profile.share_token)
    }
}

/// Gives the kept deck the link that landed for `deck_id`, whose page may have gone, or takes the
/// link off it when `token` is `None`. Another deck kept since is left alone.
fn keep_link(mut shown: Signal<Option<ShownDeck>>, deck_id: Uuid, token: Option<Uuid>) {
    let stale = shown
        .peek()
        .as_ref()
        .is_some_and(|shown| shown.link().0 == deck_id && shown.link().1 != token);
    if stale && let Some(shown) = shown.write().as_mut() {
        shown.deck.deck_profile.share_token = token;
    }
}

/// The deck view's model with the handles that perform its effects. Copy,
/// so every handler and task holds its own.
#[derive(Clone, Copy)]
pub(crate) struct Driver {
    /// The model and its writes out, kept in the root so a change still lands once the page goes.
    root: RootModel<State>,
    /// `root`'s model.
    model: Signal<State>,
    mounted: Mounted,
    /// The page's scope, which what it starts belongs to.
    page: ScopeId,
    /// Holds the move off a deleted deck while a dialog opened since is up.
    overlay_wait: OverlayWait,
    navigator: Navigator,
    toast: Toasts,
    authed: Authed,
    usage_buffer: Signal<UsageBuffer>,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    hint_open: Signal<bool>,
    /// The model has offered the page's hint, and the deck isn't in yet to pick it.
    hint_offered: Signal<bool>,
    dialogs: DeckDialogs,
    /// Whether Import's drawer is up.
    import_open: Signal<bool>,
    /// Whether Export's drawer is up.
    export_open: Signal<bool>,
    opener: DeckOpener,
    /// The per-deck undo stacks the deck cards screen walks.
    undo_store: UndoStore,
    /// The session's writes whose answer was lost, so the warnings' Remove reads a repeat as done.
    unconfirmed: Option<Signal<Unconfirmed>>,
    /// The deck is to be read again once every change is saved.
    owed: Signal<bool>,
    /// The deck kept for the next visit, above the router, so a write that outlives the page may
    /// still reach it.
    shown_deck: Signal<Option<ShownDeck>>,
}

// By hand: the handles have no `PartialEq`. One model is one driver.
impl PartialEq for Driver {
    fn eq(&self, other: &Self) -> bool {
        self.model == other.model
    }
}

/// How the Clone dialog's Save ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CloneEnd {
    /// The copy exists and the deck view is opening it.
    Cloned,
    /// The user already has a deck with that name; nothing was toasted, the dialog's field says it.
    NameTaken,
    /// Any other failure, already toasted.
    Failed,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    pub(crate) fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Clones the deck under `name` and waits for the reply, for the Clone
    /// dialog's busy Save.
    pub(crate) async fn clone_deck(self, name: String) -> CloneEnd {
        let mut model = self.model;
        let effects = model.write().update(Action::Clone { name });
        let mut end = CloneEnd::Failed;
        for effect in effects {
            if let Effect::CloneDeck {
                ticket,
                deck_id,
                name,
                id,
            } = effect
            {
                end = self.run_clone(ticket, deck_id, name, id).await;
            } else {
                self.perform(effect);
            }
        }
        end
    }

    /// Sends the clone and feeds its reply back.
    async fn run_clone(self, ticket: Ticket, deck_id: Uuid, name: String, id: Uuid) -> CloneEnd {
        let body = HttpCloneDeck {
            new_name: name,
            id: Some(id),
        };
        // A taken name shows on the dialog's name field instead of as a toast.
        let reply = self
            .authed
            .try_run_field_at(
                component::CLONE_DECK_DIALOG,
                "clone_deck",
                ClientError::is_deck_name_taken,
                |c, s| async move { c.clone_deck(deck_id, &body, &s).await },
            )
            .await;
        let end = match &reply {
            Ok(_) => CloneEnd::Cloned,
            Err(e) if e.is_deck_name_taken() => CloneEnd::NameTaken,
            Err(_) => CloneEnd::Failed,
        };
        if reply.is_ok() {
            ::components::known_decks::note_added();
        }
        self.settle(ticket, reply.ok(), |cloned| Action::Cloned {
            ticket,
            deck_id: cloned.deck_id,
        });
        end
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        match effect {
            Effect::FetchProfile { ticket, deck_id } => self.fetch_profile(ticket, deck_id),
            Effect::FetchDeck { ticket, deck_id } => self.fetch_deck(ticket, deck_id),
            Effect::DeckOvertaken => {
                let mut owed = self.owed;
                owed.set(true);
            }
            Effect::FetchCommander { ticket, card } => self.fetch_commander(ticket, card),
            // The deck, once in, says which hint the visit opens.
            Effect::OfferHint(_) => {
                let mut offered = self.hint_offered;
                offered.set(true);
            }
            Effect::RecordUndo { deck_id, action } => {
                let mut store = self.undo_store;
                store.record(deck_id, *action);
            }
            Effect::SetQuantity {
                ticket,
                deck_id,
                card,
                quantity,
            } => self.set_quantity(ticket, deck_id, card, quantity),
            Effect::ClearCommander { ticket, deck_id } => self.clear_commander(ticket, deck_id),
            Effect::RemoveCard {
                ticket,
                deck_id,
                card,
            } => self.remove_card(ticket, deck_id, card),
            Effect::CloneDeck {
                ticket,
                deck_id,
                name,
                id,
            } => {
                spawn(async move {
                    self.run_clone(ticket, deck_id, name, id).await;
                });
            }
            Effect::ShareDeck { ticket, deck_id } => self.share(ticket, deck_id),
            Effect::UnshareDeck { ticket, deck_id } => self.unshare(ticket, deck_id),
            Effect::ClearSkips { ticket, deck_id } => self.clear_skips(ticket, deck_id),
            Effect::DeleteDeck { ticket, deck_id } => self.delete(ticket, deck_id),
            Effect::Copy { text, done } => {
                let copied = clipboard::copy(&text);
                spawn(async move {
                    let told = if copied.await {
                        done
                    } else {
                        toast::copy_failed()
                    };
                    ui_toast::raise(self.toast, told);
                });
            }
            Effect::OpenDialog(dialog) => self.dialogs.open(dialog),
            Effect::OpenDrawer(drawer) => {
                let mut open = match drawer {
                    Drawer::Import => self.import_open,
                    Drawer::Export => self.export_open,
                };
                open.set(true);
            }
            Effect::Navigate(Destination::Back) => {
                let back = self
                    .model
                    .peek()
                    .deck_id()
                    .map_or(Router::DeckList {}, |id| self.opener.back_from(id));
                back_handler::back_or(self.navigator, back);
            }
            Effect::Navigate(destination) => {
                self.navigator.push(route(destination));
            }
            Effect::Replace(destination) => {
                // A clone, or Decks after a delete, takes the place of the deck's entries, its
                // Profile and the Cards under it.
                let source = self.model.peek().deck_id();
                if let Some(source) = source {
                    back_handler::replace_deck_entries(self.navigator, source, route(destination));
                } else {
                    self.navigator.replace(route(destination));
                }
            }
            Effect::Toast(raised) => ui_toast::raise(self.toast, raised),
        }
    }

    /// Feeds `reply` back as `landed`, or as a failure of `ticket` when it is
    /// `None`. The request runner has already reported a failure and raised
    /// its toast.
    fn settle<T>(self, ticket: Ticket, reply: Option<T>, landed: impl FnOnce(T) -> Action) {
        self.dispatch(reply.map_or(Action::Failed { ticket }, landed));
    }

    /// [`Self::settle`] for a write in the root. A page still up takes the reply in its own scope,
    /// so a fetch it starts ends with it. One that has gone only says what landed and keeps it for
    /// the deck's Undo.
    fn settle_write<T>(self, ticket: Ticket, reply: Option<T>, landed: impl FnOnce(T) -> Action) {
        if self.mounted.get() {
            Runtime::current().in_scope(self.page, || self.settle(ticket, reply, landed));
            return;
        }
        let mut model = self.model;
        let effects = model
            .write()
            .update(reply.map_or(Action::Failed { ticket }, landed));
        for effect in effects {
            if matches!(effect, Effect::Toast(_) | Effect::RecordUndo { .. }) {
                self.perform(effect);
            }
        }
    }

    /// The line a change to the card printed as `printing` goes out in: its oracle id's, as the
    /// Cards' writes for it do.
    fn card_line(self, deck_id: Uuid, printing: Uuid) -> (Uuid, Uuid) {
        let model = self.model.peek();
        let oracle = model.deck().and_then(|deck| {
            deck.entries
                .iter()
                .find(|entry| entry.deck_card.scryfall_data_id == printing)
                .map(|entry| entry.deck_card.oracle_id)
        });
        (deck_id, oracle.unwrap_or(printing))
    }

    /// [`Self::settle`] for a fetch of the deck itself: a not-found reply is
    /// [`Action::Gone`].
    fn settle_deck<T>(
        self,
        ticket: Ticket,
        reply: Result<T, ClientError>,
        landed: impl FnOnce(T) -> Action,
    ) {
        self.dispatch(missing_deck::settle(
            reply,
            landed,
            Action::Gone { ticket },
            Action::Failed { ticket },
        ));
    }

    fn fetch_profile(self, ticket: Ticket, deck_id: Uuid) {
        let shown = self.model.peek().profile().is_some();
        let said = profile_failure_said(shown);
        spawn(async move {
            // This deck's writes out land first, so the reply holds them, unless one stalls.
            ::components::writes_settled(
                deck_id,
                crate::outbound::timer::sleep(::components::SETTLE_WAIT),
            )
            .await;
            let reply = self
                .authed
                .try_run_on_page("load_deck", said, |c, s| async move {
                    c.fetch_deck_profile(deck_id, &s).await
                })
                .await;
            self.settle_deck(ticket, reply, |profile| Action::ProfileLoaded {
                ticket,
                profile: Box::new(profile),
            });
        });
    }

    fn fetch_deck(self, ticket: Ticket, deck_id: Uuid) {
        let shown = self.model.peek().deck().is_some();
        let said = cards_failure_said(shown);
        spawn(async move {
            // This deck's writes out land first, so the reply holds them, unless one stalls.
            ::components::writes_settled(
                deck_id,
                crate::outbound::timer::sleep(::components::SETTLE_WAIT),
            )
            .await;
            // Asked before the request, so a save that lands during the read still counts.
            let early = ::components::writes_out(deck_id);
            let reply = self
                .authed
                .try_run_on_page("load_deck", said, |c, s| async move {
                    c.fetch_deck(deck_id, &s).await
                })
                .await;
            if let Err(e) = &reply
                && cards_toast_gone(shown, e)
            {
                self.authed.toast_error(e);
            }
            let landed = reply.is_ok();
            self.settle_deck(ticket, reply, |deck| Action::DeckLoaded {
                ticket,
                deck: Box::new(deck),
            });
            // Read ahead of a save still out, so it is read again once that is in.
            if landed && early {
                let mut owed = self.owed;
                owed.set(true);
            }
        });
    }

    fn fetch_commander(self, ticket: Ticket, card: Uuid) {
        let Self {
            toast,
            usage_buffer,
            client,
            ..
        } = self;
        spawn(async move {
            let reply = match client().fetch_card(card).await {
                Ok(card) => Some(card),
                Err(e) => {
                    usage_buffer.peek().report_error(
                        screen::DECK_VIEW,
                        component::NONE,
                        "load_commander",
                        &e,
                    );
                    toast.error(
                        components::carry_title(&e.to_user_message()),
                        ToastOptions::default().duration(TOAST_NORMAL),
                    );
                    None
                }
            };
            self.settle(ticket, reply, |card| Action::CommanderLoaded {
                ticket,
                card: Box::new(card),
            });
        });
    }

    fn set_quantity(self, ticket: Ticket, deck_id: Uuid, card: Uuid, quantity: i32) {
        // PATCH sets the absolute target, not a delta from a possibly stale
        // quantity.
        let request = HttpPatchDeckCard::new(Some(quantity), None);
        let line = self.card_line(deck_id, card);
        self.root.write(Some(line), async move {
            let reply = self
                .authed
                .run("update_card_quantity", |c, s| async move {
                    c.update_deck_card(deck_id, card, &request, &s).await
                })
                .await;
            self.settle_write(ticket, reply, |_| Action::QuantitySet { ticket });
        });
    }

    fn clear_commander(self, ticket: Ticket, deck_id: Uuid) {
        let request = Slot::Commander.update_request(None);
        self.root.write(Some((deck_id, deck_id)), async move {
            let reply = self
                .authed
                .run("remove_commander", |c, s| async move {
                    c.update_deck_profile(deck_id, &request, &s).await
                })
                .await;
            self.settle_write(ticket, reply, |_| Action::CommanderCleared { ticket });
        });
    }

    /// Goes straight to the client, so a missing session reads `Session
    /// expired`, and reports a failure itself.
    fn remove_card(self, ticket: Ticket, deck_id: Uuid, card: Uuid) {
        let Self {
            toast,
            usage_buffer,
            session,
            client,
            unconfirmed,
            ..
        } = self;
        let line = self.card_line(deck_id, card);
        self.root.write(Some(line), async move {
            let result: Result<(), ClientError> = async {
                let session = session()
                    .ok_or_else(|| ClientError::Unauthorized("Session expired".to_string()))?;
                client().delete_deck_card(deck_id, card, &session).await
            }
            .await;
            // A lost earlier try that removed it reads as removed.
            let landed = unconfirmed.is_some_and(|mut unconfirmed| {
                unconfirmed
                    .write()
                    .settle(WriteKey::remove_card(deck_id, card), answer_of(&result))
                    == Verdict::LandedEarlier
            });
            let result = if landed { Ok(()) } else { result };
            let reply = match result {
                Ok(()) => Some(()),
                Err(e) => {
                    usage_buffer.peek().report_error(
                        screen::DECK_VIEW,
                        component::DECK_WARNINGS,
                        "remove_flagged_card",
                        &e,
                    );
                    toast.error(
                        components::carry_title(&e.to_user_message()),
                        ToastOptions::default().duration(TOAST_NORMAL),
                    );
                    None
                }
            };
            self.settle_write(ticket, reply, |()| Action::CardRemoved { ticket });
        });
    }

    /// Creates the deck's share link, copied when it lands even if the page has gone by then.
    fn share(self, ticket: Ticket, deck_id: Uuid) {
        let copy = self.model.peek().copy_of_link();
        // A line of its own, so no change to the deck waits for it.
        let line = (deck_id, Uuid::new_v4());
        self.root.write(Some(line), async move {
            let reply = self
                .authed
                .run_at(component::MORE_BUTTONS, "share_deck", |c, s| async move {
                    c.share_deck(deck_id, &s).await
                })
                .await;
            if let Some(shared) = &reply {
                keep_link(self.shown_deck, deck_id, Some(shared.share_token));
            }
            if self.mounted.get() && self.model.peek().awaits(ticket) {
                self.settle(ticket, reply, |shared| Action::Shared {
                    ticket,
                    token: shared.share_token,
                });
            } else if let Some(shared) = reply {
                self.perform(copy(shared.share_token));
            }
        });
    }

    /// Removes the deck's share link, seen through even if the page has gone by then.
    fn unshare(self, ticket: Ticket, deck_id: Uuid) {
        let line = (deck_id, Uuid::new_v4());
        self.root.write(Some(line), async move {
            let reply = self
                .authed
                .run_at(component::MORE_BUTTONS, "unshare_deck", |c, s| async move {
                    c.unshare_deck(deck_id, &s).await
                })
                .await;
            if reply.is_some() {
                keep_link(self.shown_deck, deck_id, None);
            }
            if self.mounted.get() && self.model.peek().awaits(ticket) {
                self.settle(ticket, reply, |()| Action::Unshared { ticket });
            }
        });
    }

    fn clear_skips(self, ticket: Ticket, deck_id: Uuid) {
        let Self {
            usage_buffer,
            session,
            client,
            ..
        } = self;
        spawn(async move {
            // Flush pending skips first so this window's not-yet-sent skips
            // are wiped too, not re-suppressed by the next flush.
            flush_loop::flush_once(&usage_buffer(), &client, &session).await;
            let reply = self
                .authed
                .run_at(
                    component::MORE_BUTTONS,
                    "clear_suppressions",
                    |c, s| async move { c.clear_deck_suppressions(deck_id, &s).await },
                )
                .await;
            self.settle(ticket, reply, |_| Action::SkipsCleared { ticket });
        });
    }

    /// Deletes the deck, seen through even if the page has gone by then. A page still up moves to
    /// Decks once no dialog opened since is up.
    fn delete(self, ticket: Ticket, deck_id: Uuid) {
        self.overlay_wait.begin();
        let line = (deck_id, Uuid::new_v4());
        self.root.write(Some(line), async move {
            // A lost earlier try that deleted it reads as deleted.
            let reply = self
                .authed
                .run_write(
                    "delete_deck",
                    WriteKey::delete_deck(deck_id),
                    |c, s| async move { c.delete_deck(deck_id, &s).await },
                )
                .await
                .or_landed(|| ());
            if reply.is_some() {
                ::components::known_decks::note_deleted();
            }
            if reply.is_some() && self.mounted.get() {
                let leave = Runtime::current().in_scope(self.page, || {
                    Callback::new(move |()| self.dispatch(Action::Deleted { ticket }))
                });
                self.overlay_wait.then(leave);
            } else {
                self.settle_write(ticket, reply, |()| Action::Deleted { ticket });
            }
        });
    }
}

/// The deck the deck route holds, the one source both its Profile and its Cards layer read: the
/// deck view fills it from its load, the Cards open on it without a fetch and write each edit back
/// into it, and the Profile takes those edits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeldDeck(pub Signal<Option<Deck>>);

/// A card the Profile's Unpriced entry sends to the Cards: the Cards open its details once it is
/// listed, then let it go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenOnCards(pub Signal<Option<Uuid>>);

/// The deck's More menu for the Cards over the Profile: the Profile holds the menu's dialogs and
/// drawers, so the Cards' head opens them through `pick`. `imported` counts the imports that
/// landed, each one a reason for the Cards to load the deck again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeckMenu {
    /// Opens a menu item's dialog or drawer.
    pub pick: Callback<MoreItem>,
    /// Opens the deck's store dialog, the menu's Buy.
    pub buy: Callback<()>,
    /// Whether the deck has store links yet, which it has once it loads with a card.
    pub buy_ready: Memo<bool>,
    /// Fetches again whatever the Profile failed to load, for the Cards' Retry.
    pub retry: Callback<()>,
    /// How many imports have landed since the deck opened.
    pub imported: Signal<u32>,
    /// Whether the deck is to be read again once every change is saved.
    pub owed: Signal<bool>,
    /// Reads the deck again, which settles `owed`.
    pub refresh: Callback<()>,
}

/// The deck's Cards screen as a full-screen layer over its Profile, where a deck opens: on every
/// route of the deck but its Profile's (`?view=profile`), sliding in and, while `leaving`, back
/// out. It sits on the overlay stack, so the OS back closes it first; closing it goes back to the
/// entry before the deck's, as the Cards screen's own back arrow does.
#[component]
fn CardsLayer(deck_id: Uuid, leaving: bool, on_animation_end: Callback<String>) -> Element {
    let navigator = use_navigator();
    let open = use_signal(|| true);
    // The Profile's header stays mounted under this one, and its drawer must not open too.
    use_own_menu();
    let layer = use_overlay_back_action(open.into(), Callback::new(move |()| navigator.go_back()));
    rsx! {
        div {
            class: if leaving { "app-cards-layer leaving" } else { "app-cards-layer" },
            style: layer().map(|z| format!("--overlay-z: {z};")),
            onanimationend: move |event: AnimationEvent| on_animation_end.call(event.animation_name()),
            CardsScreen { deck_id }
        }
    }
}

/// The app's route for a place the deck view sends the user.
fn route(destination: Destination) -> Router {
    match destination {
        Destination::Back | Destination::DeckList => Router::DeckList {},
        Destination::EditDeck(deck_id) => Router::EditDeck { deck_id },
        Destination::DeckCards(deck_id) => Router::ViewDeck {
            deck_id,
            view: Some(DeckView::Cards),
        },
        Destination::AddCards(deck_id) => Router::AddDeckCard { deck_id },
        Destination::Deck(deck_id) => Router::ViewDeck {
            deck_id,
            view: None,
        },
    }
}

/// The Profile's scrolling box, named by its content.
const PROFILE_SCROLLERS: [&str; 1] =
    [".deck-profile-screen > .screen-content > .deck-profile-column"];

#[component]
pub fn ViewDeck(deck_id: Uuid, view: Option<DeckView>) -> Element {
    let client: Signal<ZwipeClient> = use_context();
    let session: Signal<Option<Session>> = use_context();
    // The share link starts with the signed-in user's username.
    let owner = session
        .peek()
        .as_ref()
        .map_or_default(|s| s.user.username.to_string());
    let mut shown_deck: Signal<Option<ShownDeck>> = use_context();
    // The deck as last shown shows at once when it is this one; Load refetches it.
    let root = RootModel::use_new(|| {
        let mut state = State::for_owner(owner);
        let seed = shown_deck
            .peek()
            .as_ref()
            .filter(|shown| shown.deck.deck_profile.id == deck_id)
            .cloned();
        if let Some(ShownDeck { deck, commander }) = seed {
            let _ = state.update(Action::Seeded {
                deck: Box::new(deck),
                commander: commander.map(Box::new),
            });
        }
        state
    });
    use_drop(move || root.leave());
    // The Cards layer stays up until its closing animation ends.
    let cards_layer = use_layer_presence(DeckView::of_route(view) == DeckView::Cards);
    let overlay_wait = use_overlay_wait(usize::from(cards_layer.shown()));
    let driver = Driver {
        root,
        model: root.model,
        mounted: use_mounted(),
        page: use_hook(current_scope_id),
        overlay_wait,
        navigator: use_navigator(),
        toast: use_toast(),
        authed: use_authed(Screen::Deck(DeckScreen::View)),
        usage_buffer: use_context(),
        unconfirmed: try_use_context(),
        session,
        client,
        hint_open: use_signal(|| false),
        hint_offered: use_signal(|| false),
        dialogs: use_deck_dialogs(),
        import_open: use_signal(|| false),
        export_open: use_signal(|| false),
        opener: use_context(),
        undo_store: use_context(),
        owed: use_signal(|| false),
        shown_deck,
    };
    #[cfg(test)]
    tests::PAGE.set(Some(driver));
    // The Workshop button in this dock and in the Cards' dock, and the popup either opens.
    use_tune_dock(driver.authed);
    // First-deck tour: opens once per account, on a visit the Cards have no
    // hint of their own for; the header "?" reopens it on demand.
    let mut first_deck_hint_open = driver.hint_open;
    use_effect(move || {
        let mut offered = driver.hint_offered;
        if !offered() {
            return;
        }
        let model = driver.model.read();
        let Some(deck) = model.deck() else {
            return;
        };
        offered.set(false);
        // The Cards open their own hint, once they have a card to list.
        let has_cards = cards_layer.shown() && !deck.entries.is_empty();
        let seen = |hint: OneTimeHint| {
            let session = session.peek();
            session
                .as_ref()
                .is_none_or(|s| s.user.has_seen_hint(hint.key()))
        };
        if one_time::deck_page_hint(has_cards, seen) == Some(OneTimeHint::FirstDeck) {
            hint_dialog::open_and_record_hint(
                OneTimeHint::FirstDeck.key(),
                session,
                client,
                first_deck_hint_open,
            );
        }
    });
    // While the Cards cover the Profile it is gone, and it comes back as if entered fresh
    // (screen_return): its featured row deals again, and its entrances, off while covered
    // (`profile-covered` in magic.css), start in the frame it shows.
    let profile_covered = cards_layer.shown();
    let profile_returns = use_screen_returns(profile_covered);
    use_context_provider(|| ScreenReturns(profile_returns));
    // The deck as shown, kept for the next visit to it.
    use_effect(move || {
        let model = driver.model.read();
        let Some(deck) = model.deck_to_keep() else {
            return;
        };
        let next = ShownDeck {
            deck,
            commander: model.commander().cloned(),
        };
        drop(model);
        if shown_deck.peek().as_ref() != Some(&next) {
            shown_deck.set(Some(next));
        }
    });
    // A link an earlier visit made or removed can land once this one is up.
    use_effect(move || {
        let Some((deck_id, token)) = shown_deck.read().as_ref().map(ShownDeck::link) else {
            return;
        };
        let model = driver.model.peek();
        let news = model.deck_id() == Some(deck_id) && model.share_token() != token;
        drop(model);
        if news {
            driver.dispatch(Action::LinkLanded { deck_id, token });
        }
    });
    // The deck as loaded, for the Cards layer to open on.
    let held = use_signal(|| None::<Deck>);
    use_context_provider(|| HeldDeck(held));
    let open_on_cards = use_signal(|| None::<Uuid>);
    use_context_provider(|| OpenOnCards(open_on_cards));
    let mut imported = use_signal(|| 0_u32);
    // The deck's store dialog, from the head's Buy.
    let mut deck_buy_open = use_signal(|| false);
    let buy_ready = use_memo(move || driver.model.read().store_links().is_some());
    let ask_buy = use_callback(move |()| deck_buy_open.set(true));
    use_context_provider(|| DeckMenu {
        pick: Callback::new(move |item: MoreItem| driver.dispatch(Action::More(item))),
        buy: ask_buy,
        buy_ready,
        retry: Callback::new(move |()| driver.dispatch(Action::Retry)),
        imported,
        owed: driver.owed,
        refresh: Callback::new(move |()| {
            let mut owed = driver.owed;
            owed.set(false);
            driver.dispatch(Action::Refresh);
        }),
    });
    // With the Cards gone, a deck they left changes on is read again once those are saved.
    let was_up = use_signal(|| false);
    use_effect(move || {
        let (mut was_up, mut owed) = (was_up, driver.owed);
        let (up, due) = (cards_layer.shown(), owed());
        if up {
            was_up.set(true);
            return;
        }
        if !was_up.replace(false) && !due {
            return;
        }
        let Some(deck) = driver.model.peek().deck_id() else {
            return;
        };
        spawn(async move {
            let waited = ::components::writes_settled(deck, std::future::pending()).await;
            if !waited && !*owed.peek() {
                return;
            }
            // Open again by then, the Cards ask for it themselves.
            if *was_up.peek() {
                owed.set(true);
                return;
            }
            owed.set(false);
            driver.dispatch(Action::Refresh);
        });
    });
    use_effect(move || {
        let mut held = held;
        let shown = driver.model.read().deck().cloned();
        if *held.peek() != shown {
            held.set(shown);
        }
    });
    // The Cards write their edits into the held deck; the Profile takes each, so it shows the deck
    // as it stands without a fetch.
    use_effect(move || {
        let edited = held.read().clone();
        let Some(edited) = edited else {
            return;
        };
        if driver.model.peek().deck() != Some(&edited) {
            driver.dispatch(Action::DeckEdited(Box::new(edited)));
        }
    });

    // The Card targets drawer over the Profile. A save lands on the held deck, which the Profile
    // takes as it takes the Cards' edits.
    let save_targets = use_callback(move |save: TargetsSave| {
        let TargetsSave {
            deck_id,
            update,
            editor,
        } = save;
        let mut held = held;
        spawn(async move {
            let saved = driver
                .authed
                .run("save_profile", |c, s| async move {
                    c.update_deck_profile(deck_id, &update.request, &s).await
                })
                .await;
            let Some(saved) = saved else {
                editor.failed(update.ticket);
                return;
            };
            if let Some(deck) = held.write().as_mut() {
                targets::take_targets(&mut deck.deck_profile, &saved);
            }
            editor.saved(update.ticket);
        });
    });
    let targets_editor = use_targets_editor(save_targets);

    // Fetches the deck on mount and again when the route's deck id changes
    // without a remount, as cloning does (ViewDeck to ViewDeck).
    use_effect(use_reactive!(
        |deck_id| driver.dispatch(Action::Load(deck_id))
    ));
    // A load that failed offline goes again once the connection is back.
    use_back_online(Callback::new(move |()| driver.dispatch(Action::Retry)));

    // The Roles chart's tags: a description lookup from the
    // shared catalog cache and an examples-browse opener, as on the deck
    // cards view, with the examples overlay owned here.
    let cache: CatalogCache = use_context();
    use_effect(move || {
        cache.ensure_oracle_tags(client);
    });
    let describe_tag = use_callback(move |slug: String| cache.describe(&slug));
    let mut otag_examples_open = components::use_kept("otag-examples open", || false);
    let mut otag_examples_slug = components::use_kept("otag-examples slug", String::new);
    let open_examples = use_callback(move |slug: String| {
        otag_examples_slug.set(slug);
        otag_examples_open.set(true);
    });

    // The head's `?` opens the first-deck tour.
    let screen_hint = use_signal(|| Some(Callback::new(move |()| first_deck_hint_open.set(true))));
    use_context_provider(|| ScreenHint(screen_hint.into()));
    // The folds the user shut, kept for Back.
    let folded: Signal<HashSet<String>> =
        components::use_kept("deck folded", components::first_folded);
    // The Budget chips' currency, in step with the model both ways: the model's (seeded when the
    // profile lands) comes in, and a pick goes out.
    let shown_currency = use_signal(|| driver.model.peek().currency());
    use_effect(move || {
        let mut shown_currency = shown_currency;
        let model = driver.model.read().currency();
        if *shown_currency.peek() != model {
            shown_currency.set(model);
        }
    });
    // A pick is kept for the deck, so its Cards price in it and a return opens on it.
    let mut budget_picks: BudgetPicks = use_context();
    use_effect(move || {
        let picked = shown_currency();
        if driver.model.peek().currency() != picked {
            budget_picks.keep(deck_id, picked);
            driver.dispatch(Action::PickCurrency(picked));
        }
    });
    // Once the profile has seeded the model's currency, an earlier pick on this deck takes over.
    let mut pick_restored = use_signal(|| false);
    use_effect(move || {
        let seeded = driver.model.read().profile().is_some();
        if !seeded || *pick_restored.peek() {
            return;
        }
        pick_restored.set(true);
        if let Some(picked) = budget_picks.pick(deck_id)
            && driver.model.peek().currency() != picked
        {
            driver.dispatch(Action::PickCurrency(picked));
        }
    });
    // Back finds the Profile scrolled where it was left, and its chips open as they were.
    let profile_ready = use_memo(move || {
        let state = driver.model.read();
        state.profile().is_some() && !state.stats_loading()
    });
    components::use_kept_scroll(
        "deck profile scroll",
        &PROFILE_SCROLLERS,
        profile_ready.into(),
    );
    use_context_provider(|| components::KeptChips(deck_view::KEPT_CHIPS));
    let attempt_delete = use_callback(move |()| driver.dispatch(Action::Delete));
    let ask_import = use_callback(move |()| driver.dispatch(Action::More(MoreItem::ImportCards)));
    let ask_export = use_callback(move |()| driver.dispatch(Action::More(MoreItem::ExportCards)));
    let ask_clear = use_callback(move |()| driver.dispatch(Action::More(MoreItem::ClearSkips)));
    let ask_delete = use_callback(move |()| driver.dispatch(Action::More(MoreItem::DeleteDeck)));
    let ask_clone = use_callback(move |()| driver.dispatch(Action::More(MoreItem::CloneDeck)));
    let ask_share = use_callback(move |()| driver.dispatch(Action::More(MoreItem::ShareDeck)));

    // Snapshot the model once per render.
    let state = driver.model.read();
    let failed = state.status() == deck_view::Status::Failed;
    let deck_failed = state.deck_failed();
    // The head waits for the deck as well as its profile, so its price and warnings chips are
    // there when it first shows and the switch under them never drops a line after.
    let profile = state.profile().filter(|_| !state.deck_loading()).cloned();
    let metrics = state.metrics().cloned();
    let target_bars = profile
        .as_ref()
        .map(|p| targets::target_bars(p, metrics.as_ref()));
    let sections = state.sections();
    let stats_loading = state.stats_loading();
    let warnings = state.warnings().to_vec();
    let unpriced = state.unpriced_cards();
    let currency = state.currency();
    let warnings_badge = state.badge(Section::Warnings).unwrap_or_default();
    let warnings_count = state.warnings_count();
    let more_enabled: Vec<MoreItem> = MoreItem::ALL
        .into_iter()
        .filter(|item| state.is_enabled(*item))
        .collect();
    let store_links = state.store_links();
    let share_url = state.share_url();
    let share_body = state.share_body();
    let clone_name = state.clone_name();
    let delete_body = state.delete_body();
    drop(state);

    rsx! {
            div {
                // The Cards layer is a child of this screen, so a covered Profile hides its own
                // children (`profile-covered`) and makes its content inert, never the screen.
                class: if profile_covered { "screen deck-profile-screen profile-covered" } else { "screen deck-profile-screen" },
                ScreenHeader { back: move |()| driver.dispatch(Action::Back) }

                div {
                    class: "screen-content",
                    "inert": profile_covered.then_some(""),
                    if profile.is_none() && failed {
                        ScreenTitle { title: deck_view::TITLE, on_hint: move |()| first_deck_hint_open.set(true) }
                    }
                    match profile {
                        Some(deck_profile) => {
                            rsx! {
                            // The head and the switch hold still when the Profile comes back from
                            // under the Cards; only the body below them enters again.
                            div { class: "deck-profile-column",
                                  style: "width: calc(100% - 2rem); display: flex; flex-direction: column; gap: var(--panel-gap); padding: 0 0 var(--space-4);",
                                DeckHead {
                                    name: deck_profile.name.to_string(),
                                    facts: DeckFacts::of_profile(&deck_profile, metrics.as_ref(), currency).with_warnings(warnings_count),
                                    menu: rsx! {
                                        MoreMenu {
                                            id: "deck-more",
                                            items: DeckMoreActions {
                                                share: ask_share,
                                                buy: ask_buy,
                                                clone: ask_clone,
                                                import: ask_import,
                                                export: ask_export,
                                                clear_skips: ask_clear,
                                                delete: ask_delete,
                                                profile_ready: more_enabled.contains(&MoreItem::ShareDeck),
                                                buy_ready: store_links.is_some(),
                                                export_ready: more_enabled.contains(&MoreItem::ExportCards),
                                            }
                                            .items(),
                                        }
                                    },
                                }
                                // The Cards are the entry before the Profile's, so the switch goes
                                // back to them, as the OS back does.
                                DeckViewSwitch {
                                    shown: DeckView::Profile,
                                    on_pick: move |_| back_handler::back_or(driver.navigator, route(Destination::Deck(deck_id))),
                                }
                                div { class: "content-enter",
                                      style: "display: flex; flex-direction: column; gap: var(--panel-gap);",
                                // The head above needs only the profile; all of this is drawn from the
                                // deck's cards.
                                if deck_failed {
                                    LoadFailed { message: deck_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                                } else {
                                    // Keyed by deck, so the charts' tabs and the draw odds start over on
                                    // another deck.
                                    components::Remount { id: "{deck_id}",
                                        DeckStats {
                                            stats: Some(StatsProfile::from(&deck_profile)),
                                            targets: target_bars.clone().map_or(Targets::Loading, Targets::Loaded),
                                            metrics,
                                            land_target: deck_profile.own_target(TargetKind::Lands).map(i32::from),
                                            on_edit_targets: move |()| {
                                                if let Some(held) = driver.model.peek().profile() {
                                                    targets_editor.open(held);
                                                }
                                            },
                                            currency: shown_currency,
                                            folded,
                                            describe_tag,
                                            on_examples: open_examples,
                                            loading: stats_loading,
                                        }
                                    }
                                    // Warnings last, as the wide side column has them.
                                    if sections.contains(&Section::Warnings) {
                                        DeckFold { fold_key: "Warnings", title: "Warnings ({warnings_badge})", folded,
                                            DeckWarnings {
                                                warnings: warnings,
                                                unpriced,
                                                currency,
                                                on_open_unpriced: move |id: Uuid| {
                                                    let mut open_on_cards = open_on_cards;
                                                    open_on_cards.set(Some(id));
                                                    driver.navigator.push(route(Destination::DeckCards(deck_id)));
                                                },
                                                ondispatch: move |action| driver.dispatch(action),
                                            }
                                        }
                                    }
                                }
                                }

                            }
                            }
                        },
                        None if failed => rsx! {
                            ScreenLoadFailed { message: deck_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                        },
                        None => rsx! {
                            div { class: "content-enter",
                                  style: "width: calc(100% - 2rem); display: flex; flex-direction: column; gap: var(--panel-gap); padding: 0 0 var(--space-4);",
                                components::DeckHeadGhost {
                                    phone: true,
                                    featured: false,
                                    switch: rsx! {
                                        components::DeckViewSwitchGhost { shown: DeckView::Profile }
                                    },
                                    known: components::known_decks::known(
                                        deck_id,
                                        session.peek().as_ref().map(|s| s.user.id),
                                    ),
                                }
                                DeckStats {
                                    stats: None,
                                    metrics: None,
                                    land_target: None,
                                    targets: Targets::Loading,
                                    currency: shown_currency,
                                    folded,
                                    loading: true,
                                }
                            }
                        }
                    }
                }

            // The deck's own action floats at the bottom right; Share, Buy and Clone are in the
            // head's menu.
            if !failed {
                div {
                    class: "action-dock action-dock-right content-enter-delayed",
                    "inert": profile_covered.then_some(""),
                    TuneDockButton {}
                    button {
                        class: "action-dock-btn",
                        "aria-label": deck_view::EDIT,
                        onclick: move |_| driver.dispatch(Action::Edit),
                        EditIcon {}
                    }
                }
            }

            if let Some(links) = store_links {
                StoreDialog {
                    open: deck_buy_open,
                    title: buy::DECK_TITLE.to_owned(),
                    links,
                }
            }

            // What the head's More menu opens stays in sight while the Cards cover the Profile,
            // whose head opens it too.
            div { class: "deck-over-cards",
                HeldConfirmDialog {
                    open: driver.dialogs.delete,
                    title: Dialog::Delete.title(),
                    cancel: deck_view::CANCEL,
                    confirm: deck_view::DELETE,
                    on_confirm: attempt_delete,
                    {delete_body}
                }

                MoreButtons {
                    dialogs: driver.dialogs,
                    share_url: share_url,
                    share_body: share_body,
                    ondispatch: move |action| driver.dispatch(action),
                }
                ImportDeckDrawer {
                    deck_id,
                    open: driver.import_open,
                    on_imported: move |()| {
                        driver.dispatch(Action::Load(deck_id));
                        let landed = *imported.peek();
                        imported.set(landed.saturating_add(1));
                    },
                }
                ExportDeckDrawer { deck_id, open: driver.export_open }
                TuneDockPopup { deck_id }
            }

            DeckTargetsDrawer { editor: targets_editor, bars: target_bars.unwrap_or_default() }

            CloneDeckDialog {
                driver: driver,
                default_name: clone_name,
                open: driver.dialogs.clone,
            }

            if otag_examples_open() {
                OracleTagExamples { open: otag_examples_open, slug: otag_examples_slug() }
            }

            OneTimeHintDialog { open: first_deck_hint_open, hint: OneTimeHint::FirstDeck }

            if cards_layer.shown() {
                CardsLayer {
                    deck_id,
                    leaving: cards_layer.leaving(),
                    on_animation_end: move |name: String| cards_layer.ended(&name),
                }
            }

            }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    use components::OverlayBackStack;
    use dioxus::history::{History, MemoryHistory};
    use reqwest::Url;
    use zwipe_core::domain::card::card_finish::CardFinish;
    use zwipe_core::domain::deck::{Board, DeckCard, DeckEntry, DeckProfile, Quantity};
    use zwipe_core::domain::user::models::settings::GameColors;
    use zwipe_core::http::paths;
    use zwipe_ui::hint::HintTopic;

    use super::*;
    use crate::inbound::components::catalog_cache::use_catalog_cache;
    use crate::inbound::components::hint_dialog::OpenHint;
    use crate::inbound::components::navigation::leave_guard;
    use crate::inbound::components::navigation::menu::MenuOpen;
    use crate::inbound::components::navigation::menu_theme::ThemeSheetOpen;
    use crate::inbound::screens::auth::login::LoginPrefill;
    use crate::inbound::screens::deck::card::components::filter_store::use_filter_store;
    use crate::inbound::screens::deck::card::components::undo_log::use_undo_store;
    use crate::inbound::screens::deck::components::budget_pick::use_budget_picks;
    use crate::inbound::screens::deck::create::CreateDeckCommanderSeed;
    use crate::test_fixtures::{deck_profile, session};

    #[test]
    fn a_refused_refresh_toasts_over_the_deck_it_leaves_shown() {
        let refused = ClientError::InternalServerError(String::new());
        let gone = ClientError::NotFound("deck not found".to_owned());
        for (fetch, refresh, first) in [
            (
                "profile",
                profile_failure_said(true),
                profile_failure_said(false),
            ),
            ("cards", cards_failure_said(true), cards_failure_said(false)),
        ] {
            assert!(!refresh(&refused), "{fetch}: nothing on the page says it");
            assert!(!refresh(&gone), "{fetch}: the deck list doesn't say it");
            assert!(first(&refused), "{fetch}: the page says it");
        }
        assert!(!profile_failure_said(false)(&gone));
        assert!(
            cards_failure_said(false)(&gone),
            "the profile's toast says it"
        );
    }

    #[test]
    fn a_gone_deck_toasts_whichever_answer_lands_first() {
        let refused = ClientError::InternalServerError(String::new());
        let gone = ClientError::NotFound("deck not found".to_owned());
        for shown in [false, true] {
            let profile = !profile_failure_said(shown)(&gone);
            let cards = !cards_failure_said(shown)(&gone) || cards_toast_gone(shown, &gone);
            assert!(profile && cards, "shown {shown}");
        }
        assert!(
            !cards_toast_gone(false, &refused),
            "the page says a refused load"
        );
    }

    thread_local! {
        /// The driver of the page last drawn.
        pub(super) static PAGE: Cell<Option<Driver>> = const { Cell::new(None) };
    }

    /// Whether the main menu is open for the app's headers, reached from the test.
    #[derive(Clone, Copy)]
    struct Menu(Signal<bool>);

    /// The app's router signed in, and the contexts its layouts and the deck's screens read.
    fn deck_app() -> Element {
        use_context_provider(|| Signal::new(Some(session())));
        use_context_provider(|| {
            Signal::new(ZwipeClient::new(Url::parse("http://127.0.0.1:9").unwrap()))
        });
        use_context_provider(|| Signal::new(UsageBuffer::new()));
        use_context_provider(|| Signal::new(components::ThemeConfig::default()));
        use_context_provider(|| Signal::new(GameColors::default()));
        use_context_provider(|| Signal::new(components::Font::default()));
        let catalog = use_catalog_cache();
        use_context_provider(|| catalog);
        let overlays = components::use_overlay_back_stack();
        use_context_provider(|| overlays);
        let dialogs = components::use_dialog_host();
        use_context_provider(|| dialogs);
        let undo_store = use_undo_store();
        use_context_provider(|| undo_store);
        let filters = use_filter_store();
        use_context_provider(|| filters);
        let picks = use_budget_picks();
        use_context_provider(|| picks);
        use_context_provider(|| Signal::new(None::<ShownDeck>));
        use_context_provider(|| CreateDeckCommanderSeed(Signal::new(None)));
        use_context_provider(|| Signal::new(None::<HintTopic>));
        use_context_provider(|| LoginPrefill(Signal::new(None)));
        let menu = use_signal(|| false);
        use_context_provider(|| Menu(menu));
        use_context_provider(|| MenuOpen(menu));
        use_context_provider(|| ThemeSheetOpen(Signal::new(false)));
        DeckOpener::use_provider();
        rsx! {
            components::ToastStack { default_duration: components::TOAST_NORMAL,
                Router::<Router> {}
            }
        }
    }

    // Off a phone, screens start their timers on tokio.
    #[tokio::test]
    async fn the_menu_opens_once_on_a_deck_whose_cards_cover_its_profile() {
        let _turn = leave_guard::tests::fresh();
        let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path(format!(
            "/deck/get/{}",
            Uuid::nil()
        )));
        let mut dom = VirtualDom::new(deck_app);
        dom.provide_root_context(Rc::clone(&history));
        dom.rebuild_in_place();
        let settle = |dom: &mut VirtualDom| {
            for _ in 0..8 {
                dom.process_events();
                dom.render_immediate_to_vec();
            }
        };
        settle(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert_eq!(
            html.matches("class=\"nav-toggle\"").count(),
            2,
            "both headers are mounted: {html}"
        );

        let Menu(mut menu) = dom.in_scope(ScopeId::APP, consume_context);
        dom.in_scope(ScopeId::APP, || menu.set(true));
        settle(&mut dom);
        let html = dioxus_ssr::render(&dom);
        assert_eq!(html.matches("nav-toggle-open").count(), 1, "{html}");
    }

    /// [`deck_app`] with a deck of one card last shown, so its page opens on it with no server,
    /// for a user who has seen no hint.
    fn first_deck_app() -> Element {
        let app = deck_app();
        use_context_provider(|| OpenHint(Signal::new(None)));
        use_context_provider(|| {
            let card: Card = serde_json::from_str(include_str!(
                "../../../../../../zwipe-ui/src/test_support/card.json"
            ))
            .unwrap();
            let deck_card = DeckCard {
                deck_id: Uuid::nil(),
                scryfall_data_id: card.scryfall_data.id,
                oracle_id: Uuid::nil(),
                quantity: Quantity::new(1).unwrap(),
                board: Board::Deck,
                mvp_at: None,
                flagged: false,
                finish: CardFinish::default(),
            };
            let mut profile = deck_profile();
            profile.id = Uuid::nil();
            let entries = vec![DeckEntry { card, deck_card }];
            Signal::new(Some(ShownDeck {
                deck: Deck::new(profile, entries, Vec::new()),
                commander: None,
            }))
        });
        app
    }

    /// QA245: the page opened two hints at once on a user's first deck, so with the one on screen
    /// closed, the next Back closed the one under it and the screen stood still.
    #[tokio::test]
    #[expect(
        clippy::await_holding_lock,
        reason = "the test's one task holds the guard for its whole length, so nothing here waits on it"
    )]
    async fn once_a_first_decks_hint_closes_one_back_leaves_the_deck() {
        let _turn = leave_guard::tests::fresh();
        let before = Router::PrivacyPolicy {}.to_string();
        let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path(before.clone()));
        let deck = Router::ViewDeck {
            deck_id: Uuid::nil(),
            view: None,
        };
        history.push(deck.to_string());
        let mut dom = VirtualDom::new(first_deck_app);
        dom.provide_root_context(Rc::clone(&history));
        dom.rebuild_in_place();
        settle(&mut dom);
        // The Cards offer their hint once their load is answered, here by a refusal.
        for _ in 0..5 {
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
            settle(&mut dom);
        }
        let mut stack: OverlayBackStack = dom.in_scope(ScopeId::APP, consume_context);
        let mut back = |dom: &mut VirtualDom| {
            assert!(dom.in_scope(ScopeId::APP, || stack.close_top()));
            settle(dom);
            dom.in_scope(ScopeId::APP, || stack.depth())
        };
        assert_eq!(back(&mut dom), 1, "with its hint closed, only the Cards");
        assert_eq!(history.current_route(), deck.to_string(), "still the deck");
        assert_eq!(back(&mut dom), 0);
        assert_eq!(history.current_route(), before, "one Back leaves the deck");
    }

    /// The link the deck kept for the next visit carries, once a link to `linked` lands after
    /// its page has gone and the deck's page, open again with no link, has had its loads refused.
    async fn link_kept_after(linked: Uuid) -> Option<Uuid> {
        let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path(
            Router::ViewDeck {
                deck_id: Uuid::nil(),
                view: None,
            }
            .to_string(),
        ));
        let mut dom = VirtualDom::new(first_deck_app);
        dom.provide_root_context(history);
        dom.rebuild_in_place();
        settle(&mut dom);
        let shown: Signal<Option<ShownDeck>> = dom.in_scope(ScopeId::APP, consume_context);
        dom.in_scope(ScopeId::APP, || {
            keep_link(shown, linked, Some(Uuid::from_u128(9)));
        });
        for _ in 0..5 {
            settle(&mut dom);
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        }
        dom.in_scope(ScopeId::APP, || {
            shown.peek().as_ref().and_then(|shown| shown.link().1)
        })
    }

    /// QW678: the page open again saves its own deck over the kept one, so it has to learn the
    /// link too.
    #[tokio::test]
    #[expect(
        clippy::await_holding_lock,
        reason = "the test's one task holds the guard for its whole length, so nothing here waits on it"
    )]
    async fn a_link_that_lands_after_its_page_went_stays_with_that_deck_alone() {
        let _turn = leave_guard::tests::fresh();
        assert_eq!(link_kept_after(Uuid::nil()).await, Some(Uuid::from_u128(9)));
        assert_eq!(link_kept_after(Uuid::from_u128(1)).await, None);
    }

    #[tokio::test]
    async fn a_warnings_fix_that_lands_with_the_cards_open_is_on_their_undo() {
        use crate::inbound::screens::deck::card::components::undo_log::{UndoAction, UndoLog};

        let _turn = leave_guard::tests::fresh();
        let deck_id = Uuid::nil();
        let deck = Router::ViewDeck {
            deck_id,
            view: None,
        };
        let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path(deck.to_string()));
        let mut dom = VirtualDom::new(first_deck_app);
        dom.provide_root_context(history);
        dom.rebuild_in_place();
        settle(&mut dom);
        let page = PAGE.get().expect("the deck's page");
        let (live, parked) = dom.in_scope(ScopeId::APP, || {
            let log = UndoLog(Signal::new(Vec::new()));
            let mut store = page.undo_store;
            store.attach(deck_id, log);
            page.perform(Effect::RecordUndo {
                deck_id,
                action: Box::new(UndoAction::Added {
                    card_id: Uuid::from_u128(1),
                    card_name: "Island".to_owned(),
                }),
            });
            (log.0.peek().len(), store.restore(deck_id).len())
        });
        assert_eq!(
            (live, parked),
            (1, 0),
            "on the open cards' log, not under it"
        );
    }

    /// A server that answers every change with `status` a little late and every read with a 500,
    /// and the changes it was asked for, by method.
    fn slow_server(status: &'static str) -> (Url, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&asked);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let (Ok(mut stream), log) = (stream, Arc::clone(&log)) else {
                    return;
                };
                std::thread::spawn(move || {
                    let mut head = [0_u8; 4096];
                    let read = stream.read(&mut head).unwrap_or(0);
                    let head = String::from_utf8_lossy(&head[..read]).into_owned();
                    let method = head.split(' ').next().unwrap_or_default().to_owned();
                    let status = if method == "DELETE" {
                        std::thread::sleep(std::time::Duration::from_millis(150));
                        log.lock().unwrap().push(method);
                        status
                    } else {
                        "500 Internal Server Error"
                    };
                    let _ = write!(
                        stream,
                        "HTTP/1.1 {status}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                    );
                });
            }
        });
        (url, asked)
    }

    /// A server that answers `profile` to a read of its deck's profile and a 500 to the rest.
    fn profile_only_server(profile: &DeckProfile) -> Url {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let asked = format!("GET {} ", paths::deck_profile_route(profile.id));
        let body = serde_json::to_string(profile).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut head = [0_u8; 4096];
                let read = stream.read(&mut head).unwrap_or(0);
                let (status, body) = if head[..read].starts_with(asked.as_bytes()) {
                    ("200 OK", body.as_str())
                } else {
                    ("500 Internal Server Error", "")
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        url
    }

    /// QW632: with only the cards refused, the Profile drew as a deck with no cards.
    #[tokio::test]
    #[expect(
        clippy::await_holding_lock,
        reason = "the test's one task holds the guard for its whole length, so nothing here waits on it"
    )]
    async fn a_profile_whose_cards_fail_keeps_its_head_and_offers_retry() {
        let _turn = leave_guard::tests::fresh();
        let mut profile = deck_profile();
        profile.card_count = 2;
        let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path(
            Router::PrivacyPolicy {}.to_string(),
        ));
        let mut dom = VirtualDom::new(deck_app);
        dom.provide_root_context(Rc::clone(&history));
        dom.rebuild_in_place();
        let url = profile_only_server(&profile);
        let mut client: Signal<ZwipeClient> = dom.in_scope(ScopeId::APP, consume_context);
        dom.in_scope(ScopeId::APP, || client.set(ZwipeClient::new(url)));
        let deck_id = profile.id;
        dom.in_scope(ScopeId::APP, || {
            dioxus::router::root_router()
                .unwrap()
                .push(Router::ViewDeck {
                    deck_id,
                    view: Some(DeckView::Profile),
                });
        });
        let mut html = String::new();
        for _ in 0..50 {
            settle(&mut dom);
            html = dioxus_ssr::render(&dom);
            if html.contains("deck-profile-column") {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        }
        let (_, column) = html
            .split_once("deck-profile-column")
            .unwrap_or_else(|| panic!("the head is up: {html}"));
        assert!(column.contains("Test deck"), "{column}");
        assert!(!column.contains("deck-stat-body"), "bars at 0: {column}");
        let said = deck_cards::LOAD_FAILED.replace('\'', "&#39;");
        assert!(
            column.contains(&format!("<span class=\"load-failed-line\">{said}</span>")),
            "{column}"
        );
    }

    /// What was left once `action`, pressed on the deck's page, was answered with `status` after
    /// the page had gone: the changes asked for, the screen's HTML and its route.
    async fn left_during(
        status: &'static str,
        action: impl FnOnce(Uuid) -> Action,
    ) -> (Vec<String>, String, String) {
        let deck = Router::ViewDeck {
            deck_id: Uuid::nil(),
            view: None,
        };
        let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path(deck.to_string()));
        let mut dom = VirtualDom::new(first_deck_app);
        dom.provide_root_context(Rc::clone(&history));
        dom.rebuild_in_place();
        settle(&mut dom);
        let (url, asked) = slow_server(status);
        let mut client: Signal<ZwipeClient> = dom.in_scope(ScopeId::APP, consume_context);
        dom.in_scope(ScopeId::APP, || client.set(ZwipeClient::new(url)));
        let page = PAGE.get().expect("the deck's page");
        let card = page
            .model
            .peek()
            .deck()
            .and_then(|deck| deck.entries.first())
            .map(|entry| entry.deck_card.scryfall_data_id)
            .expect("its card");
        dom.in_scope(page.page, || page.dispatch(action(card)));
        dom.in_scope(ScopeId::APP, || {
            page.navigator.replace(Router::PrivacyPolicy {});
        });
        settle(&mut dom);
        assert!(!page.mounted.get(), "the page has gone");
        assert!(
            components::writes_out(Uuid::nil()),
            "the deck's reads wait for it"
        );
        for _ in 0..10 {
            settle(&mut dom);
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        }
        settle(&mut dom);
        assert!(!components::writes_out(Uuid::nil()), "it ended");
        let asked = asked.lock().unwrap().clone();
        (asked, dioxus_ssr::render(&dom), history.current_route())
    }

    /// QW647: a Warnings fix ended with the page, unsent and with nothing said.
    #[tokio::test]
    #[expect(
        clippy::await_holding_lock,
        reason = "the test's one task holds the guard for its whole length, so nothing here waits on it"
    )]
    async fn a_warnings_fix_lands_after_the_page_goes_and_a_refused_one_is_said() {
        let _turn = leave_guard::tests::fresh();
        let away = Router::PrivacyPolicy {}.to_string();
        let remove = |card| Action::RemoveCard { card };
        let refused = "data-type=\"error\"";
        let (asked, html, route) = left_during("200 OK", remove).await;
        assert_eq!(asked, ["DELETE"]);
        assert!(html.contains("Card removed"), "{html}");
        assert!(!html.contains(refused), "{html}");
        assert_eq!(route, away);
        let (asked, html, route) = left_during("500 Internal Server Error", remove).await;
        assert_eq!(asked, ["DELETE"]);
        assert!(!html.contains("Card removed"), "{html}");
        assert!(html.contains(refused), "the refusal is said: {html}");
        assert_eq!(route, away);
    }

    /// QW570: Delete ended with the page, unsent and with nothing said.
    #[tokio::test]
    #[expect(
        clippy::await_holding_lock,
        reason = "the test's one task holds the guard for its whole length, so nothing here waits on it"
    )]
    async fn a_delete_lands_after_the_page_goes_and_moves_nobody() {
        let _turn = leave_guard::tests::fresh();
        let away = Router::PrivacyPolicy {}.to_string();
        let refused = "data-type=\"error\"";
        let (asked, html, route) = left_during("200 OK", |_| Action::Delete).await;
        assert_eq!(asked, ["DELETE"]);
        assert!(!html.contains(refused), "{html}");
        assert_eq!(route, away);
        let (asked, html, route) =
            left_during("500 Internal Server Error", |_| Action::Delete).await;
        assert_eq!(asked, ["DELETE"]);
        assert!(html.contains(refused), "the refusal is said: {html}");
        assert_eq!(route, away);
    }

    /// QW570: a delete that lands under a dialog opened since moves to Decks once that closes.
    #[tokio::test]
    #[expect(
        clippy::await_holding_lock,
        reason = "the test's one task holds the guard for its whole length, so nothing here waits on it"
    )]
    async fn a_delete_leaves_the_deck_once_a_dialog_opened_since_closes() {
        let _turn = leave_guard::tests::fresh();
        let deck = Router::ViewDeck {
            deck_id: Uuid::nil(),
            view: None,
        }
        .to_string();
        let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path(deck.clone()));
        let mut dom = VirtualDom::new(first_deck_app);
        dom.provide_root_context(Rc::clone(&history));
        dom.rebuild_in_place();
        settle(&mut dom);
        let (url, asked) = slow_server("200 OK");
        let mut client: Signal<ZwipeClient> = dom.in_scope(ScopeId::APP, consume_context);
        dom.in_scope(ScopeId::APP, || client.set(ZwipeClient::new(url)));
        let page = PAGE.get().expect("the deck's page");
        dom.in_scope(page.page, || {
            let mut hint = page.hint_open;
            hint.set(false);
        });
        settle(&mut dom);
        dom.in_scope(page.page, || page.dispatch(Action::Delete));
        settle(&mut dom);
        dom.in_scope(page.page, || page.dialogs.open(Dialog::Share));
        for _ in 0..10 {
            settle(&mut dom);
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        }
        assert_eq!(*asked.lock().unwrap(), ["DELETE"]);
        assert_eq!(history.current_route(), deck, "the dialog holds the move");
        let mut stack: OverlayBackStack = dom.in_scope(ScopeId::APP, consume_context);
        dom.in_scope(ScopeId::APP, || stack.close_top());
        settle(&mut dom);
        assert_eq!(history.current_route(), Router::DeckList {}.to_string());
    }

    fn settle(dom: &mut VirtualDom) {
        for _ in 0..8 {
            dom.process_events();
            dom.render_immediate_to_vec();
        }
    }

    #[test]
    fn every_destination_has_the_app_route() {
        let deck_id = Uuid::new_v4();
        assert_eq!(route(Destination::DeckList), Router::DeckList {});
        assert_eq!(
            route(Destination::EditDeck(deck_id)),
            Router::EditDeck { deck_id }
        );
        assert_eq!(
            route(Destination::DeckCards(deck_id)),
            Router::ViewDeck {
                deck_id,
                view: Some(DeckView::Cards)
            }
        );
        assert_eq!(
            route(Destination::AddCards(deck_id)),
            Router::AddDeckCard { deck_id }
        );
        assert_eq!(
            route(Destination::Deck(deck_id)),
            Router::ViewDeck {
                deck_id,
                view: None
            }
        );
    }
}
