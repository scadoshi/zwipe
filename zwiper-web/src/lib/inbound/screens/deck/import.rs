//! Import's drawer over the deck page: performs the shared model's effects with the web's client
//! and draws [`ImportDrawer`]. What it knows and does is `zwipe_ui::screens::deck_import`.

use components::{ImportDrawer, Mounted, RootModel};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::deck::ImportDeckCardsResult;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::deck_import::{Action, Board, Effect, State};
use zwipe_ui::telemetry::vocabulary::{DeckScreen, Screen};

use crate::inbound::card_stores::CardStores;
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, open_and_record_hint};
use crate::inbound::router::Route;
use crate::inbound::telemetry;

/// Import's model with the handles that perform its effects. Copy, so every handler and task
/// holds its own.
#[derive(Clone, Copy)]
struct Driver {
    /// The model, kept in the root while an import is out, so it still lands once the page goes.
    root: RootModel<State>,
    mounted: Mounted,
    open: Signal<bool>,
    text: Signal<String>,
    url: Signal<String>,
    confirm: Signal<Option<Board>>,
    hint_open: Signal<bool>,
    authed: Authed,
    stores: CardStores,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    on_imported: Callback<()>,
    navigator: Navigator,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns: all of it while the page is
    /// up, and after that only the clearing of the deck's undo history.
    fn dispatch(self, action: Action) {
        let mut model = self.root.model;
        let effects = model.write().update(action);
        for effect in effects {
            if self.mounted.get() || matches!(effect, Effect::ClearUndo(_)) {
                self.perform(effect);
            }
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
            stores,
            ..
        } = self;
        match effect {
            Effect::OfferHint(hint) => {
                open_and_record_hint(hint, self.session, self.client, self.hint_open);
            }
            Effect::ImportDeckCards {
                ticket,
                deck_id,
                text,
                board,
                mode,
            } => {
                self.root.write(Some((deck_id, deck_id)), async move {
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
                self.root.write(Some((deck_id, deck_id)), async move {
                    // A link Archidekt can't import shows under the field instead of as a toast.
                    let reply = authed
                        .try_run_field(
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
                let mut undo = stores.undo;
                undo.write().clear(deck_id);
                // Its page may have gone, and then the next visit reads the deck.
                if self.mounted.get() {
                    self.on_imported.call(());
                }
            }
            Effect::Refill(lines) => {
                text.set(lines);
                url.set(String::new());
            }
            Effect::DeckGone => {
                open.set(false);
                self.navigator.replace(Route::DeckList {});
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
/// `on_imported`, so the page reloads the deck. Its failures report under Import.
#[component]
pub fn ImportDeckDrawer(deck_id: Uuid, open: Signal<bool>, on_imported: Callback<()>) -> Element {
    telemetry::use_telemetry_screen(Screen::Deck(DeckScreen::Import));
    let driver = Driver {
        root: RootModel::use_new(State::new),
        mounted: components::use_mounted(),
        open,
        text: use_signal(String::new),
        url: use_signal(String::new),
        confirm: use_signal(|| None),
        hint_open: use_signal(|| false),
        authed: use_authed(),
        stores: use_context(),
        session: use_context(),
        client: use_context(),
        on_imported,
        navigator: use_navigator(),
    };
    use_drop(move || driver.root.leave());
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
            model: driver.root.model,
            text: driver.text,
            url: driver.url,
            confirm: driver.confirm,
            on_action: move |action| driver.dispatch(action),
            on_hint: move |()| hint_open.set(true),
        }
        OneTimeHintDialog { hint: OneTimeHint::Import, open: hint_open }
    }
}
