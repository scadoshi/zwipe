//! Export's drawer over the deck page: the owner's deck through the shared model, a shared deck
//! from the page's own copy, both drawn by [`ExportDrawer`].

use components::{ExportDrawer, Toasts, use_toast};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::http::contracts::deck::HttpSharedDeck;
use zwipe_ui::deck::export::{self, Boards};
use zwipe_ui::screens::deck_export::{Action, Board, Effect, State, Status};
use zwipe_ui::telemetry::vocabulary::{DeckScreen, Screen};
use zwipe_ui::toast::copy_failed;

use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, open_and_record_hint};
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::telemetry;
use crate::outbound::{browser, timer};

/// Copies the decklist `text`. A copy the browser refuses sets `refused`, so the button shows no
/// check, and says so.
fn copy_list(text: &str, mut refused: Signal<bool>, toasts: Toasts) {
    refused.set(false);
    let copied = browser::copy_to_clipboard(text);
    spawn(async move {
        if !copied.await {
            refused.set(true);
            toast::raise(toasts, &copy_failed());
        }
    });
}

/// Export's model with the handles that perform its effects. Copy, so every handler and task
/// holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    open: Signal<bool>,
    hint_open: Signal<bool>,
    copy_refused: Signal<bool>,
    toasts: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    navigator: Navigator,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    fn perform(self, effect: Effect) {
        let Self {
            mut open, authed, ..
        } = self;
        match effect {
            Effect::OfferHint(hint) => {
                open_and_record_hint(hint, self.session, self.client, self.hint_open);
            }
            Effect::FetchDeck { ticket, deck_id } => {
                spawn(async move {
                    components::writes_settled(deck_id, timer::sleep(components::SETTLE_WAIT))
                        .await;
                    let reply = authed
                        .try_run_on_page(
                            "load_deck",
                            |e| !e.is_deck_gone(),
                            |c, s| async move { c.fetch_deck(deck_id, &s).await },
                        )
                        .await;
                    self.dispatch(match reply {
                        Ok(deck) => Action::Loaded {
                            ticket,
                            deck: Box::new(deck),
                        },
                        Err(e) if e.is_deck_gone() => Action::Gone { ticket },
                        Err(_) => Action::Failed { ticket },
                    });
                });
            }
            Effect::Copy(text) => copy_list(&text, self.copy_refused, self.toasts),
            Effect::DeckGone => {
                open.set(false);
                self.navigator.replace(Route::DeckList {});
            }
        }
    }
}

/// Export's drawer for the owner's `deck_id`, shown while `open`. Each open fetches the deck, so
/// the list is the deck as it is now. Its failures report under Export.
#[component]
pub fn ExportDeckDrawer(deck_id: Uuid, open: Signal<bool>) -> Element {
    telemetry::use_telemetry_screen(Screen::Deck(DeckScreen::Export));
    let driver = Driver {
        model: use_signal(State::new),
        open,
        hint_open: use_signal(|| false),
        copy_refused: use_signal(|| false),
        toasts: use_toast(),
        authed: use_authed(),
        session: use_context(),
        client: use_context(),
        navigator: use_navigator(),
    };
    use_effect(move || {
        if open() {
            driver.dispatch(Action::Load(deck_id));
        }
    });
    let model = driver.model.read();
    let status = model.status();
    let text = model.text();
    let on = Board::ALL.map(|board| (board, model.is_on(board)));
    drop(model);
    let mut hint_open = driver.hint_open;
    rsx! {
        ExportDrawer {
            open,
            status,
            text,
            on,
            on_toggle: move |board| driver.dispatch(Action::Toggle(board)),
            copy_refused: (driver.copy_refused)(),
            on_copy: move |()| driver.dispatch(Action::Copy),
            on_hint: move |()| hint_open.set(true),
            on_retry: move |()| driver.dispatch(Action::Load(deck_id)),
        }
        OneTimeHintDialog { hint: OneTimeHint::Export, open: hint_open }
    }
}

/// Export's drawer for a shared `deck` the page has already loaded, shown while `open`.
#[component]
pub fn SharedExportDrawer(deck: HttpSharedDeck, open: Signal<bool>) -> Element {
    let mut boards = use_signal(Boards::default);
    let mut hint_open = use_signal(|| false);
    let copy_refused = use_signal(|| false);
    let toasts = use_toast();
    let on = boards();
    let text = export::shared_text(&deck, on);
    let held = text.clone();
    rsx! {
        ExportDrawer {
            open,
            status: Status::Loaded,
            text: Some(text),
            on: [(Board::Deck, on.deck), (Board::Maybe, on.maybe), (Board::Side, on.side)],
            on_toggle: move |board| {
                let mut on = boards.write();
                match board {
                    Board::Deck => on.toggle_deck(),
                    Board::Maybe => on.toggle_maybe(),
                    Board::Side => on.toggle_side(),
                }
            },
            copy_refused: copy_refused(),
            on_copy: move |()| copy_list(&held, copy_refused, toasts),
            on_hint: move |()| hint_open.set(true),
        }
        OneTimeHintDialog { hint: OneTimeHint::Export, open: hint_open }
    }
}
