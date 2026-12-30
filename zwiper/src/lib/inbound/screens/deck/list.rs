//! Deck list screen.
//!
//! The list carries the deck cards screen's chip-row grammar: a single-select
//! "Group" row that folds the list into `GroupFold` groups (format, color
//! identity, or tag: a deck with several tags appears under each) or, on None,
//! lists the rows alone; a "Sort" row whose key chips and direction chip match
//! the filter sheet's Sort by and Sort order; and an unlabeled color row seeded
//! from the decks themselves (color pips, deck tags, descriptive tags) with All
//! as the reset. Group by, Show and the folds last one visit, which Back from a deck returns
//! to, scrolled where it was; the sort lasts the session, in `DeckSortMemory`.
//!
//! What the screen knows and does is `zwipe_ui::screens::deck_list`; this
//! file draws its state and performs its effects.

use std::collections::HashSet;

use components::hint::{ContentHintDialog, guide_for_one_time};
use components::icons::{self};
use components::{
    DeckGroups, DeckListControls, DockAction, ScreenLoadFailed, use_kept, use_kept_scroll,
    use_settle,
};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{Toasts, use_toast};
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::deck::list::{self, GroupBy, Sort};
use zwipe_ui::hint::one_time::{self, DeckLayout, TagsChip};
use zwipe_ui::screens::deck_list::{self, Action, Destination, Effect, State, Status};

use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::navigation::back_handler;
use crate::inbound::components::navigation::deck_opener::DeckOpener;
use crate::inbound::components::screen_header::ScreenHeader;
use crate::inbound::components::telemetry::vocabulary::{DeckScreen, Screen};
use crate::inbound::components::{hint_dialog, ui_toast};
use crate::inbound::router::Router;

/// The deck list's sort for the session, provided above the router so a
/// visit starts where the last one left it. In memory only: an app restart
/// goes back to Name, A to Z.
#[derive(Clone, Copy)]
pub(crate) struct DeckSortMemory(pub(crate) Signal<Sort>);

/// The deck list's model with the handles that perform its effects. Copy,
/// so every handler and task holds its own.
#[derive(Clone, Copy)]
struct Driver {
    model: Signal<State>,
    navigator: Navigator,
    toast: Toasts,
    authed: Authed,
    session: Signal<Option<Session>>,
    client: Signal<ZwipeClient>,
    hint_open: Signal<bool>,
    opener: DeckOpener,
    sort_memory: DeckSortMemory,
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
            navigator,
            toast,
            authed,
            mut session,
            client,
            hint_open,
            opener,
            sort_memory,
            ..
        } = self;
        match effect {
            Effect::RefreshUser => {
                let Some(s) = session.peek().clone() else {
                    return;
                };
                spawn(async move {
                    match client().fetch_user(&s).await {
                        Ok(fresh_user) => {
                            let current = session.peek().clone();
                            if let Some(mut current) = current {
                                current.user = fresh_user;
                                session.set(Some(current));
                            }
                        }
                        Err(e) => {
                            tracing::warn!("deck list user fetch failed: {e}");
                        }
                    }
                });
            }
            Effect::FetchDecks(ticket) => {
                spawn(async move {
                    let reply = authed
                        .try_run_load("load_decks", /* shown */ false, |c, s| async move {
                            components::known_decks::note(
                                s.user.id,
                                c.fetch_deck_profiles(&s).await,
                            )
                        })
                        .await;
                    self.dispatch(match reply {
                        Ok(decks) => Action::Loaded { ticket, decks },
                        Err(_) => Action::Failed { ticket },
                    });
                });
            }
            Effect::OfferHint(hint) => {
                hint_dialog::open_and_record_hint(hint.key(), session, client, hint_open);
            }
            Effect::Navigate(Destination::Home) => {
                back_handler::back_or(navigator, Router::Home {});
            }
            Effect::Navigate(destination) => {
                if let Destination::Deck(deck_id) = destination {
                    opener.record(deck_id, Router::DeckList {});
                }
                navigator.push(route(destination));
            }
            Effect::Toast(warning) => ui_toast::raise(toast, warning),
            Effect::RememberSort(sort) => {
                let DeckSortMemory(mut memory) = sort_memory;
                memory.set(sort);
            }
        }
    }
}

/// The app's route for a place the deck list sends the user.
fn route(destination: Destination) -> Router {
    match destination {
        Destination::Home => Router::Home {},
        Destination::Deck(deck_id) => Router::ViewDeck {
            deck_id,
            view: None,
        },
        Destination::CreateDeck => Router::CreateDeck,
    }
}

/// An anchor inside the box the list scrolls in.
const LIST_SCROLLERS: [&str; 1] = [".deck-list-stack"];

/// Screen displaying all user's decks with navigation to view/edit.
#[component]
pub fn DeckList() -> Element {
    use_settle();
    let sort_memory: DeckSortMemory = use_context();
    let driver = Driver {
        model: use_kept("decks model", || State::with_sort(*sort_memory.0.peek())),
        navigator: use_navigator(),
        toast: use_toast(),
        authed: use_authed(Screen::Deck(DeckScreen::List)),
        opener: use_context(),
        session: use_context(),
        client: use_context(),
        hint_open: use_signal(|| false),
        sort_memory,
    };
    let mut decks_hint_open = driver.hint_open;
    let session = driver.session;

    // Refreshes the user, so email_verified_at is current without re-login,
    // and fetches the decks, once per mount and before the first draw, so a list
    // kept for Back never shows its old decks.
    use_hook(move || driver.dispatch(Action::Load));
    // A clone can land after its deck's page has gone, with this list already read.
    components::known_decks::use_on_added(move || driver.dispatch(Action::Added));
    let listed = use_memo(move || driver.model.read().status() == Status::Loaded);
    use_kept_scroll("decks scroll", &LIST_SCROLLERS, listed.into());

    // Snapshot the model once per render.
    let state = driver.model.read();
    let loading = state.status() == Status::Loading;
    let failed = state.status() == Status::Failed;
    let empty = state.status() == Status::Empty;
    // Hide the console when there is nothing it could act on: a
    // loaded-and-empty list, or a load error.
    let show_rows = state.chips_shown();
    let group_by = state.group_by();
    let sort = state.sort();
    let sort_keys = state.sort_keys();
    let show = state.show().clone();
    let tags_open = state.tags_open();
    let tags_present = state.tags();
    let tags_chip = TagsChip::for_tags(&tags_present);
    let message = state.message();
    let groups = state.groups();
    let folded: HashSet<String> = groups
        .iter()
        .map(list::DeckGroup::key)
        .filter(|key| state.is_collapsed(key.as_str()))
        .collect();
    drop(state);

    // Unverified users are limited to 1 deck. The backend enforces this too,
    // but the model surfaces it first. With no session only the server can
    // refuse.
    let create = move |()| {
        let verified = session
            .peek()
            .as_ref()
            .is_none_or(|s| s.user.email_verified_at.is_some());
        driver.dispatch(Action::Create { verified });
    };

    rsx! {
            div { class: "screen",
                ScreenHeader {
                    back: move |()| driver.dispatch(Action::Back),
                    title: deck_list::TITLE,
                    on_hint: move |()| decks_hint_open.set(true),
                }

                // Auto-opens once per account (HINT_DECK_LIST) when the model
                // offers it; the title's ? reopens it on demand.
                ContentHintDialog {
                    open: decks_hint_open,
                    content: one_time::deck_list_with(DeckLayout::Narrow, tags_chip),
                    actions: guide_for_one_time(OneTimeHint::DeckList),
                }

                div { class: "screen-content",
                // The decks settle into place on a sort, a regroup or a filter. The app's webview
                // draws a leaving row's copy a frame late, so the new rows only fade in.
                div { class: if loading { "flex-col deck-list-stack" } else { "flex-col deck-list-stack rows-land" }, "data-settle-scope": "", "data-settle-no-copies": "",
                    // Same wrapper as the deck cards and maybeboard screens,
                    // so the console starts at the same distance from the
                    // header on all three.
                    style: "max-width: 40rem; width: 100%; padding: 0 var(--space-4);",

                    // While the decks load the whole console ghosts with the
                    // list. Once loaded, the five colors always show (a color
                    // with no matching decks just yields "No decks match",
                    // never a selected chip that vanishes), and the
                    // deck-derived tags fold behind the Tags chip.
                    if loading {
                        components::DeckListControlsGhost { group_by, sort }
                    } else if show_rows {
                        DeckListControls {
                            group_by,
                            sort,
                            sort_keys,
                            show,
                            tags: tags_present,
                            tags_open,
                            settle: true,
                            tags_fold_class: "deck-tags-fold",
                            on_action: move |action| driver.dispatch(action),
                        }
                    }
                    if loading {
                        components::DeckListGhost {}
                    }
                    if failed {
                        ScreenLoadFailed { message: deck_list::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Load) }
                    } else if empty {
                        components::DeckListEmpty { on_create: move |()| create(()) }
                    } else if let Some(message) = message {
                        components::NoMatch { message, on_clear: move |()| driver.dispatch(Action::ShowAll) }
                    }
                    DeckGroups {
                        groups,
                        grouped: group_by != GroupBy::None,
                        folded,
                        on_fold: move |key| driver.dispatch(Action::ToggleGroup(key)),
                        on_open: move |deck_id| driver.dispatch(Action::OpenDeck(deck_id)),
                    }
                }
            }

            // Create as the action dock's +, pinned bottom right.
            div { class: "action-dock action-dock-right",
                DockAction {
                    label: deck_list::CREATE,
                    icon: icons::PLUS,
                    disabled: loading,
                    class: if loading { "ghost-box" } else { "" },
                    onclick: move |()| create(()),
                }
            }
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures;

    #[test]
    fn every_destination_has_the_app_route() {
        let deck_id = test_fixtures::deck_profile().id;
        assert_eq!(route(Destination::Home), Router::Home {});
        assert_eq!(
            route(Destination::Deck(deck_id)),
            Router::ViewDeck {
                deck_id,
                view: None
            }
        );
        assert_eq!(route(Destination::CreateDeck), Router::CreateDeck);
    }
}
