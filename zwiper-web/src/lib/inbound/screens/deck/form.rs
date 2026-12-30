//! Create deck and Edit deck: one form in two modes.
//!
//! What the form knows and does is `zwipe_ui::screens::deck_form`, the app's model too; this file
//! draws it with the shared fields and pickers, opens each command-zone slot's Swipe select and
//! performs its effects.

use components::icons::{CHECK, DockIcon};
use components::{
    DeckFields, DeckFormPickers, DeckFormSkeleton, LeaveCopy, ScreenLoadFailed, TOAST_NORMAL,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{ToastOptions, Toasts, use_toast};
use uuid::Uuid;
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;
use zwipe_ui::commander::deal::Door;
use zwipe_ui::deck::form::Slot;
use zwipe_ui::deck::targets;
use zwipe_ui::generation::Ticket;
use zwipe_ui::screens::deck_cards;
use zwipe_ui::screens::deck_form::{
    self as model, Action, Destination, Effect, Mode, Open, State, Status,
};
use zwipe_ui::telemetry::SharedUsageBuffer;
use zwipe_ui::telemetry::vocabulary::{DeckScreen, Screen};

use crate::inbound::caches::CreateDeckSeed;
use crate::inbound::cards::swipe_select::{SwipeMode, SwipeSelect};
use crate::inbound::catalog::CatalogCache;
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::leave_guard::{LeaveGuard, use_leave_guard};
use crate::inbound::chrome::one_time_hint::{OneTimeHintDialog, open_and_record_hint};
use crate::inbound::chrome::shortcuts::ShortcutsScreen;
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;
use crate::inbound::screens::not_found::{DeckMissing, deck_missing};
use crate::inbound::screens::oracle_tag_dictionary::OracleTagDictionary;
use crate::inbound::screens::playstyle::use_deck_profiles;
use crate::inbound::shell::{ScreenFrame, nav};
use crate::inbound::telemetry;
use crate::outbound::timer;

/// What the leave guard asks with while the form in `mode` holds unsaved changes.
fn leave_copy(mode: Mode) -> LeaveCopy {
    LeaveCopy {
        title: model::LEAVE_TITLE,
        body: model::leave_body(mode),
        stay: model::STAY,
        leave: model::LEAVE,
    }
}

/// The Create deck screen, starting from the commander Playstyle or the maybeboard handed over.
#[component]
pub fn CreateDeck() -> Element {
    let seed: CreateDeckSeed = use_context();
    let open = use_hook(move || {
        let mut slot = seed.0;
        let taken = slot.write().take();
        Open::Create {
            seed: taken.map(Box::new),
        }
    });
    rsx! { DeckForm { open } }
}

/// The Edit deck screen for `deck_id`.
#[component]
pub fn EditDeck(deck_id: Uuid) -> Element {
    use_offer_shortcuts(ShortcutsScreen::EditDeck);
    rsx! { DeckForm { key: "{deck_id}", open: Open::Edit(deck_id) } }
}

/// The form's model with the handles that perform its effects.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    /// The name input's text, kept in step with the model.
    name: Signal<String>,
    navigator: Navigator,
    toasts: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    hint_open: Signal<bool>,
    guard: LeaveGuard,
    usage: Signal<SharedUsageBuffer>,
    /// Whether the server has no such deck, which the screen then says in place of the form.
    missing: Signal<bool>,
}

impl Driver {
    /// Applies `action` to the model and performs what it returns.
    fn dispatch(self, action: Action) {
        let mut model = self.model;
        let effects = model.write().update(action);
        let mut name = self.name;
        let held = model.peek().values().name.clone();
        if *name.peek() != held {
            name.set(held);
        }
        for effect in effects {
            self.perform(effect);
        }
    }

    /// Hands the model what `reply` brings, through `answer`.
    fn answer<T: 'static>(
        self,
        reply: impl Future<Output = Result<T, ClientError>> + 'static,
        answer: impl FnOnce(Result<T, ClientError>) -> Action + 'static,
    ) {
        spawn(async move { self.dispatch(answer(reply.await)) });
    }

    /// A quiet card search.
    fn search(self, query: CardQuery) -> impl Future<Output = Result<Vec<Card>, ClientError>> {
        let authed = self.authed;
        async move {
            authed
                .try_run_quiet("search_cards", |c, s| async move {
                    c.search_cards(&query, &s).await
                })
                .await
        }
    }

    /// `Failed`, or `NameTaken` for a taken name.
    fn save_failed(ticket: Ticket, e: &ClientError) -> Action {
        if e.is_deck_name_taken() {
            Action::NameTaken { ticket }
        } else {
            Action::Failed { ticket }
        }
    }

    fn perform(self, effect: Effect) {
        let toasts = self.toasts;
        match effect {
            Effect::OfferHint(hint) => {
                open_and_record_hint(hint, self.session, self.client, self.hint_open);
            }
            Effect::Debounce { ticket, wait } => {
                spawn(async move {
                    crate::outbound::timer::sleep(wait).await;
                    self.dispatch(Action::Debounced { ticket });
                });
            }
            Effect::FindPartner {
                picked,
                mate,
                query,
            } => {
                let found = self.search(*query);
                spawn(async move {
                    if let Ok(cards) = found.await {
                        self.dispatch(Action::PartnerSearched {
                            picked,
                            mate,
                            cards,
                        });
                    }
                });
            }
            call @ (Effect::FetchDeck { .. }
            | Effect::FetchCard { .. }
            | Effect::SearchCards { .. }
            | Effect::CreateDeck { .. }
            | Effect::UpdateDeck { .. }) => self.call(call),
            Effect::Navigate(destination) | Effect::Replace(destination)
                if route(destination).is_none() =>
            {
                self.release_if_saved();
                nav::back_or(self.navigator, Route::DeckList {});
            }
            Effect::Navigate(destination) => {
                self.release_if_saved();
                if let Some(route) = route(destination) {
                    nav::back_or(self.navigator, route);
                }
            }
            Effect::Replace(destination) => {
                self.release_if_saved();
                if let Some(route) = route(destination) {
                    self.navigator.replace(route);
                }
            }
            Effect::ShowPriceError => components::show_price_error(),
            Effect::Toast(t) => toast::raise(toasts, &t),
        }
    }

    /// Fetches Edit's deck. The page says a failure in place of the form.
    fn fetch_deck(self, ticket: Ticket, deck_id: Uuid) {
        let authed = self.authed;
        let mut missing = self.missing;
        self.answer(
            async move {
                components::writes_settled(deck_id, timer::sleep(components::SETTLE_WAIT)).await;
                authed
                    .try_run_on_page(
                        "load_deck",
                        |_| true,
                        |c, s| async move { c.fetch_deck(deck_id, &s).await },
                    )
                    .await
            },
            move |reply| match reply {
                Ok(deck) => {
                    self.dispatch(Action::CountCards(targets::deck_target_bars(&deck)));
                    Action::Loaded {
                        ticket,
                        profile: Box::new(deck.deck_profile),
                    }
                }
                // A deck the server doesn't have is the deck dead end; any other failure
                // says so in place of the form.
                Err(e) => {
                    if deck_missing(&e) {
                        missing.set(true);
                    }
                    Action::Failed { ticket }
                }
            },
        );
    }

    /// Performs one of the server calls, handing its reply back.
    fn call(self, effect: Effect) {
        let authed = self.authed;
        let toasts = self.toasts;
        let client = self.client;
        match effect {
            Effect::FetchDeck { ticket, deck_id } => self.fetch_deck(ticket, deck_id),
            Effect::FetchCard {
                ticket, card_id, ..
            } => self.answer(
                async move {
                    let http = client.peek().clone();
                    http.fetch_card(card_id).await
                },
                move |reply| match reply {
                    Ok(card) => Action::CardLoaded {
                        ticket,
                        card: Box::new(card),
                    },
                    Err(e) => {
                        toasts.error(
                            components::carry_title(&e.to_user_message()),
                            ToastOptions::default().duration(TOAST_NORMAL),
                        );
                        Action::Failed { ticket }
                    }
                },
            ),
            Effect::SearchCards { ticket, query } => {
                self.usage.peek().record_search();
                self.answer(self.search(*query), move |reply| {
                    reply.map_or(Action::Failed { ticket }, |cards| Action::Searched {
                        ticket,
                        cards,
                    })
                });
            }
            Effect::CreateDeck { ticket, request } => self.answer(
                async move {
                    authed
                        .try_run_field("create_deck", ClientError::is_deck_name_taken, |c, s| async move {
                            c.create_deck_profile(&request, &s).await
                        })
                        .await
                },
                move |reply| match reply {
                    Ok(created) => Action::Created {
                        ticket,
                        deck_id: created.id,
                    },
                    Err(e) => Self::save_failed(ticket, &e),
                },
            ),
            Effect::UpdateDeck {
                ticket,
                deck_id,
                request,
            } => self.answer(
                async move {
                    authed
                        .try_run_field("save_profile", ClientError::is_deck_name_taken, |c, s| async move {
                            c.update_deck_profile(deck_id, &request, &s).await
                        })
                        .await
                },
                move |reply| match reply {
                    Ok(saved) => {
                        components::known_decks::learn([&saved]);
                        Action::Updated { ticket }
                    }
                    Err(e) => Self::save_failed(ticket, &e),
                },
            ),
            Effect::OfferHint(_)
            | Effect::Debounce { .. }
            | Effect::FindPartner { .. }
            | Effect::Navigate(_)
            | Effect::Replace(_)
            | Effect::ShowPriceError
            | Effect::Toast(_) => {}
        }
    }

    /// Lets a move through unasked once nothing is left unsaved, as after a save.
    fn release_if_saved(self) {
        if !self.model.peek().has_unsaved_changes() {
            self.guard.release();
        }
    }
}

/// The route a destination opens, or `None` for the screen before this one.
fn route(destination: Destination) -> Option<Route> {
    match destination {
        Destination::Previous => None,
        Destination::Deck(deck_id) => Some(Route::ViewDeck {
            deck_id,
            view: None,
        }),
        Destination::DeckList => Some(Route::DeckList {}),
    }
}

/// The form for `open`.
#[component]
fn DeckForm(open: Open) -> Element {
    let mut opening = Vec::new();
    let model = use_signal(|| {
        let mut state = State::new();
        opening = state.update(Action::Load(open.clone()));
        state
    });
    let mode = model.peek().mode();
    telemetry::use_telemetry_screen(Screen::Deck(match mode {
        Mode::Create => DeckScreen::Create,
        Mode::Edit(_) => DeckScreen::Edit,
    }));
    let changed = use_memo(move || model.read().has_unsaved_changes());
    let driver = Driver {
        model,
        name: use_signal(|| model.peek().values().name.clone()),
        navigator: use_navigator(),
        toasts: use_toast(),
        authed: use_authed(),
        session: use_context(),
        client: use_context(),
        hint_open: use_signal(|| false),
        guard: use_leave_guard(changed, leave_copy(mode)),
        usage: telemetry::use_usage(),
        missing: use_signal(|| false),
    };
    use_hook(move || {
        for effect in opening {
            driver.perform(effect);
        }
    });

    let cache: CatalogCache = use_context();
    use_hook(move || {
        cache.ensure_deck_tags(driver.authed);
        cache.ensure_oracle_tags(driver.client);
    });
    let deck_tags = use_memo(move || cache.0.read().deck_tags.ready().cloned());
    let oracle_tags = use_memo(move || cache.0.read().oracle_tags.ready().cloned());
    let deck_tags_failed = use_memo(move || cache.0.read().deck_tags.answer() == Some(None));
    let retry_deck_tags = use_callback(move |(): ()| cache.ensure_deck_tags(driver.authed));
    let oracle_tags_failed = use_memo(move || cache.0.read().oracle_tags.answer() == Some(None));
    let retry_oracle_tags = use_callback(move |(): ()| cache.ensure_oracle_tags(driver.client));
    use_effect(move || driver.dispatch(Action::Catalog(deck_tags().unwrap_or_default())));
    let mut dictionary_open = use_signal(|| false);
    let swipes: Swipes = [
        use_signal(|| false),
        use_signal(|| false),
        use_signal(|| false),
        use_signal(|| false),
    ];

    let name = driver.name;
    use_effect(move || {
        let typed = name();
        if model.peek().values().name != typed {
            driver.dispatch(Action::SetName(typed));
        }
    });

    let state = model.read();
    let status = state.status();
    let save_label = state.save_label();
    let held = state.is_saving() || state.submit_held() || !state.is_filled();
    drop(state);
    let dispatch = move |action: Action| driver.dispatch(action);
    let mut hint_open = driver.hint_open;
    if (driver.missing)() {
        return rsx! {
            DeckMissing {}
        };
    }
    rsx! {
        ScreenFrame {
            title: mode.title(),
            on_hint: move |()| hint_open.set(true),
            on_back: move |()| driver.dispatch(Action::Back),
            div { class: "screen-content content-enter",
                match status {
                    Status::Ready => rsx! {
                        DeckFields { model, name, on_action: dispatch, on_swipe: move |slot| swipe_open(swipes, slot).set(true) }
                    },
                    Status::Failed => rsx! {
                        ScreenLoadFailed { message: deck_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }
                    },
                    Status::Loading => rsx! { DeckFormSkeleton {} },
                }
            }
            // Stays mounted, so the checkmark eases in once there is something to save and out
            // when there is nothing again.
            div {
                class: if save_label.is_some() { "action-dock action-dock-right deck-form-dock" } else { "action-dock action-dock-right deck-form-dock idle" },
                "inert": save_label.is_none().then_some(""),
                button {
                    class: "action-dock-btn",
                    "aria-label": save_label.unwrap_or(model::SAVE),
                    disabled: held || save_label.is_none(),
                    onclick: move |_| driver.dispatch(Action::Save),
                    DockIcon { path: CHECK }
                }
            }
        }
        DeckFormPickers {
            model,
            deck_tags: deck_tags(),
            oracle_tags: oracle_tags(),
            on_action: dispatch,
            on_dictionary: move |()| dictionary_open.set(true),
            on_retry_deck_tags: deck_tags_failed().then_some(retry_deck_tags),
            on_retry_oracle_tags: oracle_tags_failed().then_some(retry_oracle_tags),
        }
        OracleTagDictionary {
            open: dictionary_open,
            on_use: move |slug: String| driver.dispatch(Action::AdoptOracleTag(slug)),
        }
        SwipeSelects { model, swipes, on_action: dispatch }
        OneTimeHintDialog { hint: mode.hint(), open: hint_open }
    }
}

/// Each slot's Swipe select open state, in [`Slot::ALL`]'s order.
type Swipes = [Signal<bool>; 4];

/// The open state of `slot`'s Swipe select in `swipes`.
fn swipe_open(swipes: Swipes, slot: Slot) -> Signal<bool> {
    let [commander, partner, background, spell] = swipes;
    match slot {
        Slot::Commander => commander,
        Slot::Partner => partner,
        Slot::Background => background,
        Slot::SignatureSpell => spell,
    }
}

/// Each command-zone slot's Swipe select. The commander's is keyed by the format, and each pile
/// that depends on the commander by the commander, so a change deals a fresh pile.
#[component]
fn SwipeSelects(model: Signal<State>, swipes: Swipes, on_action: EventHandler<Action>) -> Element {
    let deck_profiles = use_deck_profiles();
    let deck_count = use_memo(move || {
        deck_profiles
            .read()
            .as_ref()
            .map_or(0, |decks| u32::try_from(decks.len()).unwrap_or(u32::MAX))
    });
    let zone_ids = use_memo(move || model.read().values().command_zone_oracle_ids());
    let format = model.read().values().format;
    let commander = model.read().values().commander.clone();
    let commander_key = commander
        .as_ref()
        .map_or_default(|c| c.scryfall_data.id.to_string());
    let pick = move |slot: Slot, card: Card| {
        on_action.call(Action::PickSwiped {
            slot,
            card: Box::new(card),
        });
        swipe_open(swipes, slot).set(false);
    };
    let close = move |slot: Slot| swipe_open(swipes, slot).set(false);
    rsx! {
        if let Some(format) = format {
            SwipeSelect {
                key: "{format.to_legality_key()}",
                open: swipe_open(swipes, Slot::Commander),
                mode: SwipeMode::Commanders(Door::DeckCreation(format)),
                reasons_deck_count: Some(deck_count.into()),
                exclude_oracle_ids: Some(zone_ids.into()),
                on_select: move |card: Card| pick(Slot::Commander, card),
                on_close: move |()| close(Slot::Commander),
            }
        }
        for (slot, mode) in [(Slot::Partner, SwipeMode::Partner), (Slot::SignatureSpell, SwipeMode::SignatureSpell)] {
            SwipeSelect {
                key: "{slot:?}{commander_key}",
                open: swipe_open(swipes, slot),
                mode,
                exclude_oracle_ids: Some(zone_ids.into()),
                commander: commander.clone(),
                on_select: move |card: Card| pick(slot, card),
                on_close: move |()| close(slot),
            }
        }
        SwipeSelect {
            open: swipe_open(swipes, Slot::Background),
            mode: SwipeMode::Background,
            exclude_oracle_ids: Some(zone_ids.into()),
            on_select: move |card: Card| pick(Slot::Background, card),
            on_close: move |()| close(Slot::Background),
        }
    }
}
