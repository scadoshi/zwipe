//! Export's drawer over the deck view: performs the shared model's effects with the app's client
//! and draws [`ExportDrawer`]. What it knows and does is
//! `zwipe_ui::screens::deck_export`.

use components::{ExportDrawer, Toasts, use_toast};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::screens::deck_export::{Action, Board, Effect, State};
use zwipe_ui::toast;

use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen};
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::outbound::{clipboard, timer};

/// Export's model with the handles that perform its effects. Copy, so every handler and task
/// holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    open: Signal<bool>,
    hint_open: Signal<bool>,
    copy_refused: Signal<bool>,
    toast: Toasts,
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
            mut open,
            mut copy_refused,
            authed,
            ..
        } = self;
        match effect {
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(
                    hint.key(),
                    self.session,
                    self.client,
                    self.hint_open,
                );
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
            Effect::Copy(text) => {
                copy_refused.set(false);
                let copied = clipboard::copy(&text);
                spawn(async move {
                    if !copied.await {
                        copy_refused.set(true);
                        ui_toast::raise(self.toast, toast::copy_failed());
                    }
                });
            }
            Effect::DeckGone => {
                open.set(false);
                self.navigator.replace(Router::DeckList {});
            }
        }
    }
}

/// Export's drawer for `deck_id`, shown while `open`. Each open fetches the deck, so the list is
/// the deck as it is now. Its failures report under Export.
#[component]
pub fn ExportDeckDrawer(deck_id: Uuid, open: Signal<bool>) -> Element {
    let driver = Driver {
        model: use_signal(State::new),
        open,
        hint_open: use_signal(|| false),
        copy_refused: use_signal(|| false),
        toast: use_toast(),
        authed: use_authed(Screen::Deck(DeckScreen::Export)),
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
        OneTimeHintDialog { open: hint_open, hint: OneTimeHint::Export }
    }
}
