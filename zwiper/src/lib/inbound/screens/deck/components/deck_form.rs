//! The Create deck and Edit deck screen: one form in two modes.
//!
//! What the form knows and does is `zwipe_ui::screens::deck_form`; this file draws its state, opens the swipe pickers and performs its effects.

use components::{
    DeckFields, DeckFormPickers, DeckFormSkeleton, DockAction, LeaveCopy, ScreenLoadFailed,
    TOAST_NORMAL, ToastOptions, Toasts, icons, use_toast,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;
use zwipe_core::domain::deck::DeckTagView;
use zwipe_ui::deck::form::{self, Slot};
use zwipe_ui::deck::targets;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::deck_cards;
use zwipe_ui::screens::deck_form::{
    self as model, Action, Destination, Effect, Open, State, Status,
};
use zwipe_ui::screens::swipe_select::NO_OATHBREAKER;

use super::swipe_select::{SwipeMode, SwipeSelect};
use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::catalog_cache::CatalogCache;
use crate::inbound::components::hint_dialog::{self, OneTimeHintDialog};
use crate::inbound::components::navigation::back_handler;
use crate::inbound::components::navigation::leave_guard::{LeaveGuard, use_leave_guard};
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::usage_buffer::UsageBuffer;
use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen, component, screen};
use crate::inbound::components::ui_toast;
use crate::inbound::router::Router;
use crate::inbound::screens::deck::missing_deck;
use crate::inbound::screens::oracle_tag_dictionary::OracleTagDictionary;
use crate::outbound::timer;

/// The form's model with the handles that perform its effects. Copy, so every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    /// The name input's text, kept in step with the model.
    name: Signal<String>,
    navigator: Navigator,
    toast: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    usage_buffer: Signal<UsageBuffer>,
    hint_open: Signal<bool>,
    /// Asks before the form is left with changes not yet saved.
    leave: LeaveGuard,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        self.sync_name();
        // Armed or not before the moves are made, so a save's own move to
        // the deck goes through and a Back with changes asks.
        self.leave.set(model.peek().has_unsaved_changes());
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Writes the model's name into the name input when a load changed it.
    fn sync_name(self) {
        let mut name = self.name;
        let held = self.model.peek().values().name.clone();
        if *name.peek() != held {
            name.set(held);
        }
    }

    /// Performs one effect, feeding any reply back through [`Self::dispatch`].
    /// Fetches Edit's deck; a gone deck is [`Action::Gone`].
    fn fetch_deck(self, ticket: Ticket, deck_id: Uuid) {
        let authed = self.authed;
        spawn(async move {
            components::writes_settled(deck_id, timer::sleep(components::SETTLE_WAIT)).await;
            // A deck that can't load says so in place of the form; a gone one toasts, since the
            // deck list takes the form's place.
            let reply = authed
                .try_run_on_page(
                    "load_deck",
                    |e| !e.is_deck_gone(),
                    |c, s| async move { c.fetch_deck(deck_id, &s).await },
                )
                .await;
            self.dispatch(missing_deck::settle(
                reply,
                |deck| {
                    self.dispatch(Action::CountCards(targets::deck_target_bars(&deck)));
                    Action::Loaded {
                        ticket,
                        profile: Box::new(deck.deck_profile),
                    }
                },
                Action::Gone { ticket },
                Action::Failed { ticket },
            ));
        });
    }

    fn perform(self, effect: Effect) {
        let authed = self.authed;
        let client = self.client;
        match effect {
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(
                    hint.key(),
                    self.session,
                    self.client,
                    self.hint_open,
                );
            }
            Effect::FetchDeck { ticket, deck_id } => self.fetch_deck(ticket, deck_id),
            Effect::FetchCard {
                ticket,
                slot,
                card_id,
            } => self.fetch_card(ticket, slot, card_id),
            Effect::Debounce { ticket, wait } => {
                spawn(async move {
                    timer::sleep(wait).await;
                    self.dispatch(Action::Debounced { ticket });
                });
            }
            Effect::SearchCards { ticket, query } => {
                let Some(session) = self.session.peek().clone() else {
                    self.dispatch(Action::Failed { ticket });
                    return;
                };
                self.usage_buffer.peek().record_search();
                spawn(async move {
                    // Quiet: fires per debounced keystroke; a failure only
                    // closes the results.
                    match client().search_cards(&query, &session).await {
                        Ok(cards) => self.dispatch(Action::Searched { ticket, cards }),
                        Err(e) => {
                            tracing::error!("search error: {e}");
                            self.dispatch(Action::Failed { ticket });
                        }
                    }
                });
            }
            Effect::FindPartner {
                picked,
                mate,
                query,
            } => self.find_partner(picked, mate, *query),
            Effect::CreateDeck { ticket, request } => {
                spawn(async move {
                    // A taken name shows on the name field instead of as a toast.
                    let reply = authed
                        .try_run_field_at(
                            component::NONE,
                            "create_deck",
                            ClientError::is_deck_name_taken,
                            |c, s| async move { c.create_deck_profile(&request, &s).await },
                        )
                        .await;
                    self.dispatch(match reply {
                        Ok(created) => Action::Created {
                            ticket,
                            deck_id: created.id,
                        },
                        Err(e) if e.is_deck_name_taken() => Action::NameTaken { ticket },
                        Err(_) => Action::Failed { ticket },
                    });
                });
            }
            Effect::UpdateDeck {
                ticket,
                deck_id,
                request,
            } => {
                spawn(async move {
                    let reply = authed
                        .try_run_field_at(component::NONE, "save_profile", ClientError::is_deck_name_taken, |c, s| async move {
                            c.update_deck_profile(deck_id, &request, &s).await
                        })
                        .await;
                    self.dispatch(match reply {
                        Ok(saved) => {
                            components::known_decks::learn([&saved]);
                            Action::Updated { ticket }
                        }
                        Err(e) if e.is_deck_name_taken() => Action::NameTaken { ticket },
                        Err(_) => Action::Failed { ticket },
                    });
                });
            }
            // The form navigates only from Back and Edit's save, both to the
            // screen it came from.
            Effect::Navigate(destination) => match route(destination) {
                Some(route) => {
                    back_handler::back_or(self.navigator, route);
                }
                None => self.navigator.go_back(),
            },
            Effect::Replace(destination) => match route(destination) {
                Some(route) => {
                    self.navigator.replace(route);
                }
                None => self.navigator.go_back(),
            },
            Effect::ShowPriceError => components::show_price_error(),
            Effect::Toast(toast) => ui_toast::raise(self.toast, toast),
        }
    }

    /// Fetches one of Edit's saved command-zone cards. A failure is reported and toasted here, as the card fetch runs outside the request runner.
    fn fetch_card(self, ticket: Ticket, slot: Slot, card_id: Uuid) {
        let client = self.client;
        spawn(async move {
            match client().fetch_card(card_id).await {
                Ok(card) => self.dispatch(Action::CardLoaded {
                    ticket,
                    card: Box::new(card),
                }),
                Err(e) => {
                    let op = match slot {
                        Slot::Commander => "load_commander",
                        Slot::Partner => "load_partner",
                        Slot::Background => "load_background",
                        Slot::SignatureSpell => "load_signature_spell",
                    };
                    self.usage_buffer.peek().report_error(
                        screen::DECK_EDIT,
                        component::NONE,
                        op,
                        &e,
                    );
                    self.toast.error(
                        components::carry_title(&e.to_user_message()),
                        ToastOptions::default().duration(TOAST_NORMAL),
                    );
                    self.dispatch(Action::Failed { ticket });
                }
            }
        });
    }

    /// Searches the partner a "Partner with" commander names; a failure only logs.
    fn find_partner(self, picked: Uuid, mate: String, query: CardQuery) {
        let client = self.client;
        spawn(async move {
            let Some(session) = self.session.peek().clone() else {
                return;
            };
            match client().search_cards(&query, &session).await {
                Ok(cards) => {
                    if form::named_partner(&cards, &mate).is_none() {
                        tracing::warn!("partner autofill: no exact match for {mate}");
                    }
                    self.dispatch(Action::PartnerSearched {
                        picked,
                        mate,
                        cards,
                    });
                }
                Err(e) => tracing::warn!("partner autofill search failed: {e}"),
            }
        });
    }
}

/// The route a destination opens, or `None` for the screen before this one.
fn route(destination: Destination) -> Option<Router> {
    match destination {
        Destination::Previous => None,
        Destination::Deck(deck_id) => Some(Router::ViewDeck {
            deck_id,
            view: None,
        }),
        Destination::DeckList => Some(Router::DeckList {}),
    }
}

/// The Create deck or Edit deck screen, as `open` says.
#[component]
pub(crate) fn DeckForm(open: Open) -> Element {
    let session: Signal<Option<Session>> = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let (telemetry, host_screen) = match open {
        Open::Create { .. } => (Screen::Deck(DeckScreen::Create), screen::DECK_CREATE),
        Open::Edit(_) => (Screen::Deck(DeckScreen::Edit), screen::DECK_EDIT),
    };

    // Opening the form takes in the seed or starts the deck fetch, and keeps
    // what the model asks for to perform below.
    let mut opening = Vec::new();
    let model = use_signal(|| {
        let mut state = State::new();
        opening = state.update(Action::Load(open.clone()));
        state
    });
    let driver = Driver {
        model,
        name: use_signal(|| model.peek().values().name.clone()),
        navigator: use_navigator(),
        toast: use_toast(),
        authed: use_authed(telemetry),
        session,
        client,
        usage_buffer: use_context(),
        hint_open: use_signal(|| false),
        leave: use_leave_guard(LeaveCopy {
            title: model::LEAVE_TITLE,
            body: model::leave_body(model.peek().mode()),
            stay: model::STAY,
            leave: model::LEAVE,
        }),
    };
    // A change that reaches the model some other way arms the guard too.
    let leave = driver.leave;
    use_effect(move || leave.set(model.read().has_unsaved_changes()));
    let mut hint_open = driver.hint_open;
    use_hook(move || {
        for effect in opening {
            driver.perform(effect);
        }
    });

    // Server-driven deck-tag catalog for the picker and the oracle tag seed:
    // read from the app-wide catalog cache (warmed after session), empty until
    // loaded.
    let cache: CatalogCache = use_context();
    use_effect(move || {
        if let Some(s) = session() {
            cache.ensure_deck_tags(client, s);
        }
    });
    let deck_tags_catalog =
        use_memo(move || -> Option<Vec<DeckTagView>> { cache.0.read().deck_tags.ready().cloned() });
    let retry_deck_tags = use_callback(move |(): ()| {
        if let Some(s) = session.peek().clone() {
            cache.ensure_deck_tags(client, s);
        }
    });
    let deck_tags_failed = use_memo(move || cache.0.read().deck_tags.answer() == Some(None));
    use_effect(move || cache.ensure_oracle_tags(client));
    let oracle_tags_catalog = use_memo(move || cache.0.read().oracle_tags.ready().cloned());
    let oracle_tags_failed = use_memo(move || cache.0.read().oracle_tags.answer() == Some(None));
    let retry_oracle_tags = use_callback(move |(): ()| cache.ensure_oracle_tags(client));
    let mut dictionary_open = use_signal(|| false);
    use_effect(move || {
        driver.dispatch(Action::Catalog(deck_tags_catalog().unwrap_or_default()));
    });

    // The name input writes its own signal; the model hears each change.
    let name = driver.name;
    use_effect(move || {
        let typed = name();
        if model.peek().values().name != typed {
            driver.dispatch(Action::SetName(typed));
        }
    });

    // Each command-zone field's Zwipe-select overlay, opened by its Swipe chip.
    let mut show_commander_swipe = use_signal(|| false);
    let mut show_partner_swipe = use_signal(|| false);
    let mut show_background_swipe = use_signal(|| false);
    let mut show_signature_spell_swipe = use_signal(|| false);
    let open_swipe = move |slot: Slot| {
        let mut show = match slot {
            Slot::Commander => show_commander_swipe,
            Slot::Partner => show_partner_swipe,
            Slot::Background => show_background_swipe,
            Slot::SignatureSpell => show_signature_spell_swipe,
        };
        show.set(true);
    };

    // Reactive Zwipe-select modes: derived from the current format / commander.
    let commander_mode = use_memo(move || model.read().values().format.map(SwipeMode::Commander));
    let partner_mode = use_memo(move || {
        let commander = model.read().values().commander.clone().map(Box::new);
        Some(SwipeMode::Partner(commander))
    });
    let background_mode = use_memo(|| Some(SwipeMode::Background));
    let spell_mode = use_memo(move || {
        model
            .read()
            .values()
            .commander
            .as_ref()
            .map(|c| SwipeMode::SignatureSpell(c.scryfall_data.color_identity.clone()))
    });

    // Every slot's pile leaves out the cards already in the command zone.
    let zone_ids = use_memo(move || model.read().values().command_zone_oracle_ids());

    let state = model.read();
    let mode = state.mode();
    let status = state.status();
    let saving = state.is_saving();
    let submit_held = state.submit_held() || !state.is_filled();
    let save_label = state.save_label();
    drop(state);
    let dispatch = move |action: Action| driver.dispatch(action);

    rsx! {
            div { class: "screen",
                ScreenHeader {
                    back: move |()| driver.dispatch(Action::Back),
                    title: mode.title(),
                    on_hint: move |()| hint_open.set(true),
                }

                div { class: "screen-content content-enter",
                div { class: "deck-form",
                    match status {
                        Status::Ready => rsx! {
                            DeckFields {
                                model,
                                name,
                                on_action: dispatch,
                                on_swipe: open_swipe,
                                tap_clears: true,
                            }
                        },
                        Status::Failed => rsx! {
                            ScreenLoadFailed { message: deck_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                        },
                        Status::Loading => rsx! { DeckFormSkeleton {} }
                    }
                }
            }

            // Save as the action dock's checkmark, pinned bottom right. It stays mounted and
            // eases in while there is something to save, out when there is nothing again;
            // dimmed while the save is out, the name is empty or the name's error line shows.
            div {
                class: if save_label.is_some() { "action-dock action-dock-right deck-form-dock" } else { "action-dock action-dock-right deck-form-dock idle" },
                "inert": save_label.is_none().then_some(""),
                DockAction {
                    label: save_label.unwrap_or(model::SAVE),
                    icon: icons::CHECK,
                    disabled: saving || submit_held || save_label.is_none(),
                    onclick: move |()| driver.dispatch(Action::Save),
                }
            }
            }
            SwipeSelect {
                host_screen,
                open: show_commander_swipe,
                mode: commander_mode,
                exclude_oracle_ids: Some(zone_ids.into()),
                on_select: move |card: Card| {
                    driver.dispatch(Action::PickSwiped { slot: Slot::Commander, card: Box::new(card) });
                    show_commander_swipe.set(false);
                },
                on_close: move |()| show_commander_swipe.set(false),
            }
            SwipeSelect {
                host_screen,
                open: show_partner_swipe,
                mode: partner_mode,
                exclude_oracle_ids: Some(zone_ids.into()),
                on_select: move |card: Card| {
                    driver.dispatch(Action::PickSwiped { slot: Slot::Partner, card: Box::new(card) });
                    show_partner_swipe.set(false);
                },
                on_close: move |()| show_partner_swipe.set(false),
            }
            SwipeSelect {
                host_screen,
                open: show_background_swipe,
                mode: background_mode,
                exclude_oracle_ids: Some(zone_ids.into()),
                on_select: move |card: Card| {
                    driver.dispatch(Action::PickSwiped { slot: Slot::Background, card: Box::new(card) });
                    show_background_swipe.set(false);
                },
                on_close: move |()| show_background_swipe.set(false),
            }
            SwipeSelect {
                host_screen,
                open: show_signature_spell_swipe,
                mode: spell_mode,
                no_mode_line: NO_OATHBREAKER,
                exclude_oracle_ids: Some(zone_ids.into()),
                on_select: move |card: Card| {
                    driver.dispatch(Action::PickSwiped { slot: Slot::SignatureSpell, card: Box::new(card) });
                    show_signature_spell_swipe.set(false);
                },
                on_close: move |()| show_signature_spell_swipe.set(false),
            }

            DeckFormPickers {
                model,
                deck_tags: deck_tags_catalog(),
                oracle_tags: oracle_tags_catalog(),
                on_action: dispatch,
                on_dictionary: move |()| dictionary_open.set(true),
                on_retry_deck_tags: deck_tags_failed().then_some(retry_deck_tags),
                on_retry_oracle_tags: oracle_tags_failed().then_some(retry_oracle_tags),
            }
            OracleTagDictionary {
                open: dictionary_open,
                on_use: move |slug: String| driver.dispatch(Action::AdoptOracleTag(slug)),
            }
            OneTimeHintDialog { open: hint_open, hint: mode.hint() }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use reqwest::Url;
    use zwipe_ui::screens::deck_form::Results;

    use super::*;
    use crate::inbound::components::navigation::leave_guard;

    thread_local! {
        /// The driver the stand-in form built.
        static DRIVER: RefCell<Option<Driver>> = const { RefCell::new(None) };
    }

    #[derive(Clone, Debug, PartialEq, Routable)]
    enum Route {
        #[route("/")]
        FormStandIn {},
    }

    /// Builds the form's driver over a new deck, with no session.
    #[component]
    fn FormStandIn() -> Element {
        let driver = Driver {
            model: use_signal(State::new),
            name: use_signal(String::new),
            navigator: use_navigator(),
            toast: use_toast(),
            authed: use_authed(Screen::Deck(DeckScreen::Create)),
            session: use_context(),
            client: use_context(),
            usage_buffer: use_context(),
            hint_open: use_signal(|| false),
            leave: use_leave_guard(LeaveCopy {
                title: "",
                body: "",
                stay: "",
                leave: "",
            }),
        };
        DRIVER.with(|held| *held.borrow_mut() = Some(driver));
        rsx! {}
    }

    fn signed_out_app() -> Element {
        use_context_provider(|| Signal::new(None::<Session>));
        use_context_provider(|| {
            Signal::new(ZwipeClient::new(Url::parse("http://127.0.0.1:9").unwrap()))
        });
        use_context_provider(|| Signal::new(UsageBuffer::new()));
        rsx! {
            components::ToastStack { default_duration: TOAST_NORMAL,
                Router::<Route> {}
            }
        }
    }

    #[tokio::test]
    async fn a_search_with_no_session_closes_its_results() {
        let _turn = leave_guard::tests::fresh();
        let mut dom = VirtualDom::new(signed_out_app);
        dom.rebuild_in_place();
        let driver = DRIVER.with(|held| held.borrow_mut().take()).unwrap();
        dom.in_scope(ScopeId::APP, || {
            let typed = driver.model.write_unchecked().update(Action::Type {
                slot: Slot::Commander,
                text: "krenko".to_owned(),
            });
            let [Effect::Debounce { ticket, .. }] = typed.as_slice() else {
                panic!("a long enough query waits: {typed:?}");
            };
            assert_eq!(
                driver.model.peek().results(Slot::Commander),
                Some(Results::Searching)
            );
            driver.dispatch(Action::Debounced { ticket: *ticket });
            assert_eq!(driver.model.peek().results(Slot::Commander), None);
        });
    }
}
