//! The suggested commanders, which the Commanders screen lists:
//! [`use_suggestions`] drives zwipe-ui's [`suggested_commanders`](zwipe_ui::screens::suggested_commanders)
//! model, which deals the list a page at a time from the merged
//! commander ranking under the screen's filter and edits it, [`SuggestedSection`]
//! draws it with its Swipe and its rows, and [`SuggestedOverlays`] holds its
//! Clear skips dialog and its Swipe select. [`use_held`] loads the builder
//! profile Playstyle draws and the deck count the reasons count against.

use components::hint::HintButton;
use components::{
    AlertDialog, COMMANDER_LIST_CLASS, DialogAction, ListMore, MAYBEBOARD, MoreGhostRows, MoreMenu,
    MoreMenuItem, Mounted, PlainSection, TOAST_LONG, spawn_write, spawn_write_in_order, use_kept,
    use_mounted,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, Toasts, use_toast};
use uuid::Uuid;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::deck::deck_profile::DeckProfile;
use zwipe_core::http::contracts::suggestions::HttpBuilderProfile;
use zwipe_ui::commander::deal::{Door, LIST_PAGE_ROWS};
use zwipe_ui::commander::more_ghosts::MoreItem;
use zwipe_ui::generation::Generation;
use zwipe_ui::hint::HintTopic;
use zwipe_ui::screens::suggested_commanders::{self as suggested, Action, Effect, Page, State};

use super::rows::SuggestionRow;
use crate::inbound::caches::CreateDeckSeed;
use crate::inbound::card_stores::CardStores;
use crate::inbound::cards::swipe_select::{SwipeMode, SwipeSelect};
use crate::inbound::chrome::authed::{Authed, use_authed};
use crate::inbound::chrome::toast;
use crate::inbound::router::Route;

/// What [`use_held`] asks the suggestions route for: no list, only the profile and deck count,
/// since the list deals from the merged ranking.
const HELD_LIMIT: u32 = 0;

/// The list's more options menu.
const MORE_MENU_ID: &str = "suggested-more";

/// The suggested commanders list: its [`State`] and what its rows, Swipe and Clear skips do.
/// Cheap to copy; every field is a signal or a callback.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Suggestions {
    /// The list's model.
    model: Signal<State>,
    /// The user's deck count, which the reasons count against; 0 before it loads.
    pub(crate) deck_count: Signal<u32>,
    filter: Signal<CardQueryBuilder>,
    /// Whether Swipe's pile over this list is open, which the screen's title opens.
    pub(crate) swipe_open: Signal<bool>,
    /// Whether the rows the screen opens with are in, Show more's too on a return to it.
    pub(crate) settled: Signal<bool>,
    clear_open: Signal<bool>,
    dispatch: Callback<Action>,
    create_with: Callback<Card>,
}

impl Suggestions {
    /// Opens the Clear skips dialog.
    pub(crate) fn ask_clear(mut self) {
        self.clear_open.set(true);
    }

    /// Deals the first page again, for the failed load's Retry.
    pub(crate) fn retry(self) {
        self.dispatch.call(Action::Redeal);
    }

    /// Whether the first page is still out.
    pub(crate) fn is_loading(self) -> bool {
        self.model.read().is_loading()
    }

    /// Whether a first page failed with nothing to show.
    pub(crate) fn load_failed(self) -> bool {
        self.model.read().load_failed()
    }

    /// The rows' cards, in order.
    pub(crate) fn cards(self) -> Vec<Card> {
        self.model.read().cards()
    }
}

/// The held ranking's load: what it holds and the tickets that keep an old reply from landing.
#[derive(Clone, Copy)]
pub(crate) struct Held {
    /// The user's deck count; 0 before the first load.
    pub(crate) deck_count: Signal<u32>,
    /// The builder profile the load carries.
    pub(crate) profile: Signal<Option<HttpBuilderProfile>>,
    /// Whether the first load is still out.
    pub(crate) is_loading: Signal<bool>,
    /// Whether a load failed with nothing to show.
    pub(crate) load_failed: Signal<bool>,
    reload: Signal<u32>,
    loads: Signal<Generation>,
}

impl Held {
    /// Loads again with the first load's ghosts up, for the failed load's Retry.
    pub(crate) fn refetch(self) {
        let Self {
            mut is_loading,
            mut reload,
            ..
        } = self;
        is_loading.set(true);
        reload.with_mut(|tick| *tick = tick.wrapping_add(1));
    }
}

/// Loads the builder profile and deck count from the suggestions route, again on every
/// [`Held::refetch`]. Each load takes a ticket and only the newest one's reply lands.
pub(crate) fn use_held() -> Held {
    let authed = use_authed();
    let load = Held {
        deck_count: use_signal(|| 0u32),
        profile: use_signal(|| None),
        is_loading: use_signal(|| true),
        load_failed: use_signal(|| false),
        reload: use_signal(|| 0u32),
        loads: use_signal(Generation::default),
    };
    let Held {
        mut deck_count,
        mut profile,
        mut is_loading,
        mut load_failed,
        reload,
        mut loads,
    } = load;
    use_effect(move || {
        let _tick = reload();
        let ticket = loads.write().next_ticket();
        spawn(async move {
            // Quiet: the list says it failed inline, with Retry, so a toast would only repeat it.
            let reply = authed
                .try_run_quiet("load_suggestions", |c, s| async move {
                    c.commander_suggestions(HELD_LIMIT, &s).await
                })
                .await;
            if !loads.peek().is_current(ticket) {
                return;
            }
            match reply {
                Ok(found) => {
                    deck_count.set(found.deck_count);
                    profile.set(found.profile);
                    load_failed.set(false);
                }
                Err(_) => load_failed.set(profile.peek().is_none()),
            }
            is_loading.set(false);
        });
    });
    load
}

/// The user's decks, `None` until they load: quiet, so a failure leaves them unknown.
pub(crate) fn use_deck_profiles() -> Signal<Option<Vec<DeckProfile>>> {
    use_deck_profiles_load().0
}

/// [`use_deck_profiles`] with the load it runs, to call again after a failure.
pub(crate) fn use_deck_profiles_load() -> (Signal<Option<Vec<DeckProfile>>>, Callback<()>) {
    let authed = use_authed();
    let mut deck_profiles: Signal<Option<Vec<DeckProfile>>> = use_signal(|| None);
    let load = use_callback(move |()| {
        spawn(async move {
            let found = authed
                .run_quiet("load_deck_profiles", |c, s| async move {
                    components::known_decks::note(s.user.id, c.fetch_deck_profiles(&s).await)
                })
                .await;
            deck_profiles.set(found);
        });
    });
    use_hook(move || load.call(()));
    (deck_profiles, load)
}

/// Create deck from a suggestion: the create gate the deck list's Create
/// shares, an unverified account having one deck at most.
fn use_create_gate() -> Callback<Card> {
    let navigator = use_navigator();
    let session: Signal<Option<Session>> = use_context();
    let toast = use_toast();
    let seed: CreateDeckSeed = use_context();
    let deck_profiles = use_deck_profiles();
    let at_deck_limit = move || {
        session().is_some_and(|s| {
            s.user.email_verified_at.is_none()
                && deck_profiles.read().as_ref().is_some_and(|p| !p.is_empty())
        })
    };
    use_callback(move |card: Card| {
        if at_deck_limit() {
            toast.warning(
                components::carry_title("Verify your email to create more than one deck"),
                ToastOptions::default().duration(TOAST_LONG),
            );
        } else {
            let mut slot = seed.0;
            slot.set(Some(card));
            navigator.push(Route::CreateDeck {});
        }
    })
}

/// The list's model with the handles that perform its effects. Copy, so every handler and task
/// holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    authed: Authed,
    toasts: Toasts,
    mounted: Mounted,
    stores: Option<CardStores>,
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

    /// Hands a write's reply to the list while the screen is up, else raises only its toast: a
    /// save or skip lands even after the screen goes.
    fn landed(self, reply: Action) {
        if self.mounted.get() {
            self.dispatch(reply);
            return;
        }
        for effect in State::new().update(reply) {
            if let Effect::Toast(t) = effect {
                toast::raise(self.toasts, &t);
            }
        }
    }

    /// Performs one of the list's effects.
    fn perform(self, effect: Effect) {
        let authed = self.authed;
        match effect {
            Effect::Deal {
                ticket,
                request,
                page,
            } => {
                let op = match page {
                    Page::First => "deal_suggestions",
                    Page::More => "deal_more_suggestions",
                };
                spawn(async move {
                    let request = *request;
                    let result = authed
                        .try_run_quiet(
                            op,
                            |c, s| async move { c.deal_commanders(request, &s).await },
                        )
                        .await;
                    let (reply, error) = match result {
                        Ok(found) => (Ok(found), None),
                        Err(e) => (Err(()), Some(e)),
                    };
                    self.dispatch(Action::Page { ticket, reply });
                    // A first page that fails with no rows says so inline, with Retry; any other
                    // failed deal has only the toast to say it.
                    if let Some(e) = error
                        && !self.model.peek().load_failed()
                    {
                        authed.toast_failed(&e, None);
                    }
                });
            }
            Effect::AddMaybeboard(oracle_id) => {
                let failed = self.model.peek().add_failed(oracle_id);
                spawn_write_in_order(MAYBEBOARD, async move {
                    if authed
                        .try_run_saying(
                            "add_commander_maybeboard",
                            |e| e.user_message_or(&failed),
                            |c, s| async move {
                                c.add_commander_maybeboard_card(oracle_id, &s).await
                            },
                        )
                        .await
                        .is_ok()
                    {
                        if let Some(stores) = self.stores {
                            stores.maybeboard_written();
                        }
                        self.landed(Action::Saved(oracle_id));
                    }
                });
            }
            Effect::Dismiss(oracle_id) => {
                let failed = self.model.peek().skip_failed(oracle_id);
                spawn_write(async move {
                    if authed
                        .try_run_saying(
                            "dismiss_commander",
                            |e| e.user_message_or(&failed),
                            |c, s| async move { c.dismiss_commander(oracle_id, &s).await },
                        )
                        .await
                        .is_ok()
                    {
                        self.landed(Action::Dismissed(oracle_id));
                    }
                });
            }
            Effect::ClearDismissals => {
                spawn_write(async move {
                    if authed
                        .try_run_saying(
                            "clear_commander_dismissals",
                            |e| e.user_message_or(suggested::CLEAR_SKIPS_FAILED),
                            |c, s| async move { c.clear_commander_dismissals(&s).await },
                        )
                        .await
                        .is_ok()
                    {
                        self.landed(Action::Cleared);
                    }
                });
            }
            Effect::Toast(t) => toast::raise(self.toasts, &t),
        }
    }
}

/// Deals the suggested commanders a page at a time from the merged ranking under the screen's
/// `filter`, and holds what their list does ([`State`]). A filter change, Swipe select closing
/// and Clear skips deal again from the top.
pub(crate) fn use_suggestions(filter: Signal<CardQueryBuilder>) -> Suggestions {
    let swipe_open = use_signal(|| false);
    let clear_open = use_signal(|| false);
    let mut settled = use_signal(|| false);
    let held = use_held();
    let model = use_signal(State::new);
    let driver = Driver {
        model,
        authed: use_authed(),
        toasts: use_toast(),
        mounted: use_mounted(),
        stores: try_use_context::<CardStores>(),
    };
    let dispatch = use_callback(move |action: Action| driver.dispatch(action));

    // The first page, on mount and on a filter change.
    use_effect(move || {
        let applied = filter();
        dispatch.call(Action::Load(Box::new(applied)));
    });

    // Back to the screen deals Show more's page again under the first when it was open, and the
    // list has settled once that is in or has failed.
    let mut more_open = use_kept("suggested more open", || false);
    let mut reopening = use_signal(|| *more_open.peek());
    use_effect(move || {
        let state = model.read();
        let (loading, offers) = (state.is_loading(), state.offers_more());
        let open = state.entries().len() > LIST_PAGE_ROWS;
        let dealing = loading || (!open && state.ghosts().drawn());
        drop(state);
        if !loading && reopening.replace(false) && offers {
            dispatch.call(Action::ShowMore);
        } else if !dealing {
            more_open.set(open);
            settled.set(true);
        }
    });

    // The overlay's swipes dismissed and saved commanders the list must not
    // show any more, so closing it deals again.
    let mut swipe_was_open = use_signal(|| false);
    use_effect(move || {
        if swipe_open() {
            swipe_was_open.set(true);
        } else if *swipe_was_open.peek() {
            swipe_was_open.set(false);
            dispatch.call(Action::Redeal);
        }
    });

    let create_with = use_create_gate();

    Suggestions {
        model,
        deck_count: held.deck_count,
        filter,
        swipe_open,
        settled,
        clear_open,
        dispatch,
        create_with,
    }
}

/// The list's section, titled `title`: the list's `?` and Swipe in its head by the title and
/// Clear skips in the more options menu beside them, the empty lines and the rows, each expanding into `expanded_card`. Show more's ghost rows sit between the rows held
/// before it and the rows its page dealt. `controls` sit first under its heading.
#[component]
pub(crate) fn SuggestedSection(
    list: Suggestions,
    title: &'static str,
    expanded_card: Signal<Option<Uuid>>,
    controls: Element,
) -> Element {
    let Suggestions {
        model,
        deck_count,
        dispatch,
        create_with,
        ..
    } = list;
    let state = model.read();
    let items = state
        .layout()
        .into_iter()
        .map(|item| (item.key(|s| s.card.scryfall_data.id.to_string()), item));
    let ghosts = state.ghosts().clone();
    let offers = state.offers_more();
    let line = state.ranked_line();
    let empty = state.empty_line();
    drop(state);
    let on_maybe =
        use_callback(move |oracle_id: Uuid| dispatch.call(Action::Maybeboard(oracle_id)));
    let on_dismiss = use_callback(move |oracle_id: Uuid| dispatch.call(Action::Dismiss(oracle_id)));
    let ask_clear = use_callback(move |()| list.ask_clear());
    rsx! {
        // The clear waits in the more options menu.
        PlainSection {
            title,
            class: COMMANDER_LIST_CLASS,
            hint: rsx! {
                HintButton { topic: HintTopic::SuggestionList }
            },
            actions: rsx! {
                MoreMenu {
                    id: MORE_MENU_ID,
                    items: vec![MoreMenuItem::danger(suggested::CLEAR_SKIPS, ask_clear)],
                }
            },
            {controls}
            if let Some(line) = line {
                div { class: "activity-total activity-total-group",
                    span { class: "chip-note", {line} }
                }
            }
            if let Some(empty) = empty {
                div { class: "activity-total activity-total-group",
                    span { class: "chip-note", {empty} }
                }
            }
            // One keyed run, so rows a later page joins after never change parent.
            for (key, item) in items {
                Fragment { key: "{key}",
                    {match item {
                        MoreItem::Row(suggestion) => rsx! {
                            SuggestionRow {
                                suggestion,
                                deck_count: deck_count(),
                                expanded_card,
                                on_start: create_with,
                                on_maybe,
                                on_dismiss,
                            }
                        },
                        MoreItem::Ghosts => rsx! {
                            MoreGhostRows {
                                ghosts: ghosts.clone(),
                                on_animation_end: move |name: String| dispatch.call(Action::GhostsEnded(name)),
                            }
                        },
                    }}
                }
            }
        }
        // Show more sits under the list and deals one page, once per deal, so it leaves on its
        // exit while the page loads.
        ListMore {
            offers,
            leaves: true,
            // Taken when its page went out, which spends it; a press while a top-up is out isn't.
            onclick: move |()| {
                dispatch.call(Action::ShowMore);
                !model.peek().offers_more()
            },
        }
    }
}

/// The list's Clear skips dialog and its Swipe select, which starts from the screen's filter.
#[component]
pub(crate) fn SuggestedOverlays(list: Suggestions) -> Element {
    let Suggestions {
        filter,
        deck_count,
        mut swipe_open,
        clear_open,
        dispatch,
        create_with,
        ..
    } = list;
    let clear_dismissals = use_callback(move |()| dispatch.call(Action::ClearSkips));
    rsx! {
        AlertDialog {
            open: clear_open,
            title: suggested::CLEAR_SKIPS_TITLE,
            actions: vec![
                DialogAction::Dismiss("Cancel".into()),
                DialogAction::Confirm {
                    label: suggested::CLEAR_SKIPS.into(),
                    danger: true,
                    on_confirm: clear_dismissals,
                },
            ],
            {suggested::CLEAR_SKIPS_LINE}
        }
        SwipeSelect {
            open: swipe_open,
            mode: SwipeMode::Commanders(Door::Suggested),
            start_filter: Some(filter.into()),
            reasons_deck_count: Some(deck_count.into()),
            on_select: move |card: Card| {
                swipe_open.set(false);
                create_with.call(card);
            },
            on_close: move |()| swipe_open.set(false),
        }
    }
}
