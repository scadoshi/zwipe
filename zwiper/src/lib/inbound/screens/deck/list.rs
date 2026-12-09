//! Deck list screen.
//!
//! The list carries the deck cards screen's chip-row grammar: a single-select
//! "Group by" row that folds the list into `GroupFold` groups (format, color
//! identity, or tag: a deck with several tags appears under each) or, on None,
//! lists the rows alone; a "Sort" row whose key chips and direction chip match
//! the filter sheet's Sort by and Sort order; and an unlabeled color row seeded
//! from the decks themselves (color pips, deck tags, descriptive tags) with All
//! as the reset. Group by and Show last one visit; the sort lasts the session, in
//! `DeckSortMemory`.
//!
//! What the screen knows and does is `zwipe_ui::screens::deck_list`; this
//! file draws its state and performs its effects.

use components::icons::{self};
use components::{Chip, DeckEntry, DockAction, GroupFold, LoadFailed, ScreenTitle};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use dioxus_primitives::toast::{Toasts, use_toast};
use zwipe_client::ZwipeClient;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_ui::deck::list::{self, GroupBy, Sort};
use zwipe_ui::screens::deck_list::{self, Action, Destination, Effect, State, Status};

use crate::inbound::components::auth::authed::{Authed, use_authed};
use crate::inbound::components::hint_dialog::OneTimeHintDialog;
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
                    // try_run reports a failure and raises its error toast.
                    let reply = authed
                        .try_run("load_decks", |c, s| async move {
                            c.fetch_deck_profiles(&s).await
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

/// Screen displaying all user's decks with navigation to view/edit.
#[component]
pub fn DeckList() -> Element {
    let sort_memory: DeckSortMemory = use_context();
    let driver = Driver {
        model: use_signal(|| State::with_sort(*sort_memory.0.peek())),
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
    // and fetches the decks, once per mount.
    use_effect(move || driver.dispatch(Action::Load));

    // Snapshot the model once per render.
    let state = driver.model.read();
    let loading = state.status() == Status::Loading;
    let failed = state.status() == Status::Failed;
    // Hide the console when there is nothing it could act on: a
    // loaded-and-empty list, or a load error.
    let show_rows = state.chips_shown();
    let group_by = state.group_by();
    let sort = state.sort();
    let sort_keys = state.sort_keys();
    let all_on = state.show().is_all();
    let picked_colors = state.show().colors.clone();
    let picked_tags = state.show().tags.clone();
    let tags_open = state.tags_open();
    let tags_present = state.tags();
    let folded_picks = state.folded_picks();
    let message = state.message();
    let mut groups: Vec<(list::DeckGroup, bool)> = Vec::new();
    for group in state.groups() {
        let expanded = !state.is_collapsed(&group.key());
        groups.push((group, expanded));
    }
    drop(state);

    rsx! {
            div { class: "screen",
                ScreenHeader { back: move |()| driver.dispatch(Action::Back) }

                // Auto-opens once per account (HINT_DECK_LIST) when the model
                // offers it; the title's ? reopens it on demand.
                OneTimeHintDialog { open: decks_hint_open, hint: OneTimeHint::DeckList }

                div { class: "screen-content",
                    ScreenTitle { title: deck_list::TITLE, on_hint: move |()| decks_hint_open.set(true) }
                div { class: "flex-col deck-list-stack",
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
                        div { class: "chip-row",
                            span { class: "chip-row-label", {deck_list::GROUP_BY} }
                            for option in GroupBy::ALL {
                                Chip {
                                    key: "{option.label()}",
                                    selected: group_by == option,
                                    onclick: move |_| driver.dispatch(Action::PickGroupBy(option)),
                                    "{option.label()}"
                                }
                            }
                        }
                        // The key chips pick, the last chip turns the order around.
                        div { class: "chip-row",
                            span { class: "chip-row-label", {deck_list::SORT} }
                            for by in sort_keys {
                                Chip {
                                    key: "{by.label()}",
                                    selected: sort.by == by,
                                    onclick: move |_| driver.dispatch(Action::PickSort(by)),
                                    "{by.label()}"
                                }
                            }
                            Chip {
                                selected: false,
                                onclick: move |_| driver.dispatch(Action::FlipSortDirection),
                                "{sort.direction}"
                            }
                        }
                        // The colors carry their own meaning, so the row needs no label.
                        div { class: "chip-row deck-color-row",
                            Chip {
                                selected: all_on,
                                onclick: move |_| driver.dispatch(Action::ShowAll),
                                {deck_list::SHOW_ALL}
                            }
                            for color in Color::all() {
                                Chip {
                                    key: "{color.to_short_name()}",
                                    selected: picked_colors.contains(&color),
                                    onclick: move |_| driver.dispatch(Action::ToggleColor(color)),
                                    i {
                                        class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost",
                                        "aria-hidden": "true",
                                    }
                                    span { class: "sr-only", "{color.to_long_name()}" }
                                }
                            }
                            // The Tags fold chip shows only when some deck has a tag.
                            if !tags_present.is_empty() {
                                Chip {
                                    selected: tags_open,
                                    onclick: move |_| driver.dispatch(Action::ToggleTagFold),
                                    // The card rows' disclosure arrow at the left, as on every
                                    // fold: sideways folded, down open.
                                    span {
                                        class: if tags_open { "chip-fold-arrow expanded" } else { "chip-fold-arrow" },
                                        "\u{25B8}"
                                    }
                                    {deck_list::TAGS}
                                }
                                // The tags that are on stay in the row while folded.
                                if !tags_open {
                                    for (key, label) in folded_picks {
                                        Chip {
                                            key: "{key}",
                                            selected: true,
                                            onclick: move |_| driver.dispatch(Action::ToggleTag(key.clone())),
                                            "{label}"
                                        }
                                    }
                                }
                            }
                        }
                        // The full tag row folds open and closed under the Show row.
                        if !tags_present.is_empty() {
                            div { class: if tags_open { "collapsible open" } else { "collapsible" },
                                div { class: "collapsible-inner",
                                    div { class: "chip-row",
                                        for (key, label) in tags_present {
                                            Chip {
                                                key: "{key}",
                                                selected: picked_tags.contains(&key),
                                                onclick: move |_| driver.dispatch(Action::ToggleTag(key.clone())),
                                                "{label}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if loading {
                        components::DeckListGhost {}
                    }
                    if failed {
                        LoadFailed { message: deck_list::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Load) }
                    } else if let Some(message) = message {
                        div { class: "message-empty",
                            span { class: "chip-note", {message} }
                        }
                    }
                    // Group by None lists the rows alone, in a group's grid with no head; a
                    // real grouping folds each group under its head, as a deck's card list does.
                    if group_by == GroupBy::None {
                        div { class: "deck-group deck-ungrouped",
                            div { class: "deck-fold-body",
                                div { class: "deck-fold-inner",
                                    for (group, _) in groups {
                                        for profile in group.decks {
                                            DeckEntry {
                                                key: "{profile.id}",
                                                onopen: {
                                                    let deck_id = profile.id;
                                                    move |()| driver.dispatch(Action::OpenDeck(deck_id))
                                                },
                                                profile,
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        for (group, expanded) in groups {
                            GroupFold {
                                key: "{group.key()}",
                                // A color group reads as its pips and count alone.
                                title: if group.pips.as_ref().is_some_and(|p| !p.is_empty()) { String::new() } else { group.header.clone() },
                                pips: group.pips.clone(),
                                count: group.decks.len(),
                                class: "deck-group row-enter",
                                open: expanded,
                                on_toggle: {
                                    let group_key = group.key();
                                    move |()| driver.dispatch(Action::ToggleGroup(group_key.clone()))
                                },
                                for profile in group.decks {
                                    DeckEntry {
                                                key: "{profile.id}",
                                                onopen: {
                                                    let deck_id = profile.id;
                                                    move |()| driver.dispatch(Action::OpenDeck(deck_id))
                                                },
                                                profile,
                                            }
                                }
                            }
                        }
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
                    onclick: move |()| {
                        // Unverified users are limited to 1 deck. The backend
                        // enforces this too, but the model surfaces it first.
                        // With no session only the server can refuse.
                        let verified = session
                            .peek()
                            .as_ref()
                            .is_none_or(|s| s.user.email_verified_at.is_some());
                        driver.dispatch(Action::Create { verified });
                    },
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
