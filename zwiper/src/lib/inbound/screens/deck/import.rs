//! Import's drawer over the deck view: performs the shared model's effects with the app's client
//! and draws [`ImportDrawer`]. What it knows and does is
//! `zwipe_ui::screens::deck_import`.

use components::ImportDrawer;
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::deck::ImportDeckCardsResult;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::deck_import::{Action, Board, Effect, State};

use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen, component};
use crate::inbound::router::Router;
use crate::inbound::screens::deck::card::components::undo_log::UndoStore;

/// Import's model with the handles that perform its effects. Copy, so every handler and task
/// holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    open: Signal<bool>,
    text: Signal<String>,
    url: Signal<String>,
    confirm: Signal<Option<Board>>,
    hint_open: Signal<bool>,
    authed: Authed,
    undo_store: UndoStore,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    on_imported: Callback<()>,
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
            mut text,
            mut url,
            mut confirm,
            authed,
            mut undo_store,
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
            Effect::ImportDeckCards {
                ticket,
                deck_id,
                text,
                board,
                mode,
            } => {
                spawn(async move {
                    let reply = authed
                        .try_run("import_cards", |c, s| async move {
                            c.import_deck_cards(deck_id, &text, board, mode, &s).await
                        })
                        .await;
                    self.settle(ticket, reply);
                });
            }
            Effect::ImportArchidektDeck {
                ticket,
                deck_id,
                url,
                board,
                mode,
            } => {
                spawn(async move {
                    // A link Archidekt can't import shows under the field instead of as a toast.
                    let reply = authed
                        .try_run_field_at(
                            component::NONE,
                            "import_cards",
                            ClientError::is_archidekt_link,
                            |c, s| async move {
                                c.import_archidekt_deck(deck_id, &url, board, mode, &s)
                                    .await
                            },
                        )
                        .await;
                    self.settle(ticket, reply);
                });
            }
            Effect::ConfirmReplace(board) => confirm.set(Some(board)),
            Effect::ClearUndo(deck_id) => {
                undo_store.clear(deck_id);
                self.on_imported.call(());
            }
            Effect::Refill(lines) => {
                text.set(lines);
                url.set(String::new());
            }
            Effect::DeckGone => {
                open.set(false);
                self.navigator.replace(Router::DeckList {});
            }
        }
    }

    /// Hands the import's `reply` to the model.
    fn settle(self, ticket: Ticket, reply: Result<ImportDeckCardsResult, ClientError>) {
        self.dispatch(match reply {
            Ok(result) => Action::Imported { ticket, result },
            Err(e) if e.is_deck_gone() => Action::Gone { ticket },
            Err(ClientError::Network(_)) => Action::Lost { ticket },
            Err(e) => Action::Failed {
                ticket,
                on_field: e.is_archidekt_link().then(|| e.to_user_message()),
            },
        });
    }
}

/// Import's drawer for `deck_id`, shown while `open`. Each open starts the model over, unless a
/// result landed while it was shut. A run that brought cards in, or whose answer was lost, calls
/// `on_imported`, so the deck view reloads the deck. Its failures report under Import.
#[component]
pub fn ImportDeckDrawer(deck_id: Uuid, open: Signal<bool>, on_imported: Callback<()>) -> Element {
    let driver = Driver {
        model: use_signal(State::new),
        open,
        text: use_signal(String::new),
        url: use_signal(String::new),
        confirm: use_signal(|| None),
        hint_open: use_signal(|| false),
        authed: use_authed(Screen::Deck(DeckScreen::Import)),
        undo_store: use_context(),
        session: use_context(),
        client: use_context(),
        on_imported,
        navigator: use_navigator(),
    };
    use_effect(move || {
        if open() {
            driver.dispatch(Action::Open(deck_id));
        } else {
            driver.dispatch(Action::Shut);
        }
    });
    let mut hint_open = driver.hint_open;
    rsx! {
        ImportDrawer {
            open,
            model: driver.model,
            text: driver.text,
            url: driver.url,
            confirm: driver.confirm,
            on_action: move |action| driver.dispatch(action),
            on_hint: move |()| hint_open.set(true),
        }
        OneTimeHintDialog { open: hint_open, hint: OneTimeHint::Import }
    }
}
