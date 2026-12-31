//! Import's drawer over the deck view: performs the shared model's effects with the app's client
//! and draws [`ImportDrawer`]. What it knows and does is
//! `zwipe_ui::screens::deck_import`.

use components::{ImportDrawer, Mounted, RootModel};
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
    /// The model, kept in the root while an import is out, so it still lands once the page goes.
    root: RootModel<State>,
    mounted: Mounted,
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

/// The drawer's [`Driver`], which opens and shuts its model with `open`.
fn use_driver(deck_id: Uuid, open: Signal<bool>, on_imported: Callback<()>) -> Driver {
    let driver = Driver {
        root: RootModel::use_new(State::new),
        mounted: components::use_mounted(),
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
    use_drop(move || driver.root.leave());
    use_effect(move || {
        if open() {
            driver.dispatch(Action::Open(deck_id));
        } else {
            driver.dispatch(Action::Shut);
        }
    });
    driver
}

/// Import's drawer for `deck_id`, shown while `open`. Each open starts the model over, unless a
/// result landed while it was shut. A run that brought cards in, or whose answer was lost, calls
/// `on_imported`, so the deck view reloads the deck. Its failures report under Import.
#[component]
pub fn ImportDeckDrawer(deck_id: Uuid, open: Signal<bool>, on_imported: Callback<()>) -> Element {
    let driver = use_driver(deck_id, open, on_imported);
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
        OneTimeHintDialog { open: hint_open, hint: OneTimeHint::Import }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    use dioxus::history::{History, MemoryHistory};
    use reqwest::Url;
    use zwipe_ui::generation::Generation;

    use super::*;
    use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
    use crate::inbound::screens::deck::card::components::undo_log::{UndoAction, use_undo_store};
    use crate::test_fixtures::session;

    const DECK: Uuid = Uuid::from_u128(1263);

    thread_local! {
        /// The drawer's driver, its scope and whether its page is up.
        static PAGE: Cell<Option<(Driver, ScopeId, Signal<bool>)>> = const { Cell::new(None) };
    }

    #[derive(Clone, Debug, PartialEq, Routable)]
    enum Route {
        #[route("/")]
        Page {},
    }

    /// Import's driver, on a page of its own.
    #[component]
    fn Importing(up: Signal<bool>) -> Element {
        let open = use_signal(|| false);
        let driver = use_driver(DECK, open, Callback::new(|()| {}));
        use_hook(|| PAGE.set(Some((driver, dioxus::core::current_scope_id(), up))));
        rsx! {}
    }

    #[component]
    fn Page() -> Element {
        let up = use_signal(|| true);
        rsx! {
            if up() {
                Importing { up }
            }
        }
    }

    /// The app signed in, with no server to answer.
    fn app() -> Element {
        use_context_provider(|| Signal::new(Some(session())));
        use_context_provider(|| {
            Signal::new(ZwipeClient::new(Url::parse("http://127.0.0.1:9").unwrap()))
        });
        use_context_provider(|| Signal::new(UsageBuffer::new()));
        let undo_store = use_undo_store();
        use_context_provider(|| undo_store);
        rsx! {
            components::ToastStack { default_duration: components::TOAST_NORMAL,
                Router::<Route> {}
            }
        }
    }

    fn settle(dom: &mut VirtualDom) {
        for _ in 0..8 {
            dom.process_events();
            dom.render_immediate_to_vec();
        }
    }

    /// A page left with its import out and a change in the deck's undo history.
    fn left_importing(history: Rc<dyn History>) -> (VirtualDom, Driver) {
        let mut dom = VirtualDom::new(app);
        dom.provide_root_context(history);
        dom.rebuild_in_place();
        settle(&mut dom);
        let (driver, page, mut up) = PAGE.get().expect("the page");
        dom.in_scope(page, || {
            let mut undo = driver.undo_store;
            let action = UndoAction::Added {
                card_id: Uuid::from_u128(2),
                card_name: "Island".to_owned(),
            };
            undo.push(DECK, action);
            driver.dispatch(Action::Open(DECK));
            driver.dispatch(Action::Submit {
                input: "1 Island".to_owned(),
            });
        });
        dom.in_scope(ScopeId::APP, || up.set(false));
        settle(&mut dom);
        assert!(driver.open.try_peek().is_err(), "the page has gone");
        assert!(
            components::writes_out(DECK),
            "the import ended with its page"
        );
        (dom, driver)
    }

    #[tokio::test]
    async fn an_import_answered_after_its_page_went_turns_undo_off() {
        let (mut dom, driver) = left_importing(Rc::new(MemoryHistory::with_initial_path("/")));
        let undo = driver.undo_store;
        assert_eq!(undo.restore(DECK).len(), 1, "nothing has answered yet");
        for _ in 0..50 {
            tokio::time::sleep(Duration::from_millis(20)).await;
            settle(&mut dom);
            if !components::writes_out(DECK) {
                break;
            }
        }
        assert!(!components::writes_out(DECK), "it ended");
        assert_eq!(
            undo.restore(DECK).len(),
            0,
            "the cards may be in the deck, so its old history is void"
        );
    }

    #[tokio::test]
    async fn a_gone_deck_moves_nobody_who_left_its_page() {
        let history: Rc<dyn History> = Rc::new(MemoryHistory::with_initial_path("/"));
        let (mut dom, driver) = left_importing(Rc::clone(&history));
        let gone = Err(ClientError::NotFound("deck not found".to_owned()));
        dom.in_scope(ScopeId::APP, || {
            driver.settle(Generation::default().next_ticket(), gone);
        });
        settle(&mut dom);
        assert_eq!(history.current_route(), "/");
    }
}
