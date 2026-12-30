//! Decks: every deck the user has, with Group by, Sort, the color row and its tags,
//! collapsible groups (the rows alone under Group by None), and Create deck behind its gate:
//! a Create deck button after the title's `?` where the page draws the title, the dock's `+`
//! where the top bar carries it. On a keyboard the arrows and `h` `j` `k` `l` walk the decks as
//! laid out, across the groups, and Enter opens one (the shared row cursor).
//!
//! The deck tags fold behind the `Tags` chip as in the app, at every width. On
//! a wide window each group lays its rows out two to a line with larger art.

use std::collections::HashSet;

use components::deck_cursor::use_row_list_cursor;
use components::icons::{DockIcon, PLUS};
use components::{
    CreateDeckButton, DeckGroups, DeckListControls, ScreenLoadFailed, TOAST_LONG, use_kept,
    use_kept_scroll, use_title_in_header,
};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::deck::DeckProfile;
use zwipe_ui::deck::list::{self, GroupBy, Show, SortBy};
use zwipe_ui::hint::one_time::TagsChip;
use zwipe_ui::screens::deck_list::{self, Action};
use zwipe_ui::telemetry::vocabulary::{DeckScreen, Screen};

use crate::inbound::chrome::authed::use_authed;
use crate::inbound::chrome::one_time_hint::{
    DeckListHintDialog, OneTimeHint, open_and_record_hint,
};
use crate::inbound::chrome::shortcuts::ShortcutsScreen;
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::router::Route;
use crate::inbound::session::ensure_fresh::ensure_fresh;
use crate::inbound::shell::{DeckOpener, ScreenFrame};
use crate::inbound::telemetry;
use crate::outbound::deck_sort_store::DeckSortStore;
use crate::outbound::session_store::SessionStore;

/// An anchor inside the box the list scrolls in.
const LIST_SCROLLERS: [&str; 1] = [".deck-list-stack"];

/// The deck list screen.
#[component]
pub fn DeckList() -> Element {
    telemetry::use_telemetry_screen(Screen::Deck(DeckScreen::List));
    use_offer_shortcuts(ShortcutsScreen::DeckList);
    use_row_list_cursor("decks");
    let navigator = use_navigator();
    let opener: DeckOpener = use_context();
    let client: Signal<ZwipeClient> = use_context();
    let mut session: Signal<Option<Session>> = use_context();
    let toast = use_toast();
    let authed = use_authed();
    let hint_open = use_signal(|| false);
    let title_in_header = use_title_in_header();
    let mut hint_fired = use_signal(|| false);

    // Back from a deck finds the list as it was left: its groups, folds, picks and scroll.
    let mut group_by = use_kept("decks group_by", GroupBy::default);
    // The order Decks was last left in, from browser storage.
    let mut sort = use_signal(|| DeckSortStore::browser().load());
    let mut set_sort = move |next| {
        sort.set(next);
        DeckSortStore::browser().save(next);
    };
    let mut collapsed: Signal<HashSet<String>> = use_kept("decks collapsed", HashSet::new);
    let mut show = use_kept("decks show", Show::default);
    let mut tags_open = use_kept("decks tags_open", || false);

    // The user, so the Create gate reads a current verification state. A
    // failure only logs.
    use_hook(move || {
        if session.peek().is_none() {
            return;
        }
        spawn(async move {
            // The stored session holds no access token on a first load, so it is freshened
            // before the user is asked for.
            let fetched = match ensure_fresh(session, client).await {
                Ok(current) => {
                    let http = client.peek().clone();
                    http.fetch_user(&current).await
                }
                Err(e) => Err(e),
            };
            match fetched {
                Ok(fresh) => {
                    let latest = session.peek().clone();
                    if let Some(mut latest) = latest {
                        latest.user = fresh;
                        SessionStore::browser().infallible_save(&latest);
                        session.set(Some(latest));
                    }
                }
                Err(e) => tracing::warn!("deck list user fetch failed: {e}"),
            }
        });
    });

    // The decks as last read, which a failed read again leaves on show.
    let mut last_read = use_signal(|| None::<Vec<DeckProfile>>);
    let mut decks: Resource<Result<Vec<DeckProfile>, ClientError>> =
        use_resource(move || async move {
            let shown = last_read.peek().is_some();
            let read = authed
                .try_run_load("load_decks", shown, |c, s| async move {
                    components::known_decks::note(s.user.id, c.fetch_deck_profiles(&s).await)
                })
                .await;
            match read {
                Ok(read) => {
                    last_read.set(Some(read.clone()));
                    Ok(read)
                }
                Err(e) => last_read.peek().clone().ok_or(e),
            }
        });
    components::known_decks::use_on_added(move || decks.restart());

    let listed = use_memo(move || matches!(&*decks.read(), Some(Ok(_))));
    use_kept_scroll("decks scroll", &LIST_SCROLLERS, listed.into());

    // The hint teaches the chip rows, which an empty list hides, so it waits
    // for a list with decks.
    use_effect(move || {
        let has_decks = decks
            .read()
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .is_some_and(|p| !p.is_empty());
        if has_decks && !*hint_fired.peek() {
            hint_fired.set(true);
            open_and_record_hint(OneTimeHint::DeckList, session, client, hint_open);
        }
    });

    let on_create = move |(): ()| {
        let at_limit = session.peek().as_ref().is_some_and(|s| {
            s.user.email_verified_at.is_none()
                && decks
                    .peek()
                    .as_ref()
                    .and_then(|r| r.as_ref().ok())
                    .is_some_and(|p| !p.is_empty())
        });
        if at_limit {
            toast.warning(
                components::carry_title("Verify your email to create more than one deck"),
                ToastOptions::default().duration(TOAST_LONG),
            );
        } else {
            navigator.push(Route::CreateDeck {});
        }
    };

    let profiles: Option<Vec<DeckProfile>> =
        decks.read().as_ref().and_then(|r| r.as_ref().ok()).cloned();
    let errored = matches!(&*decks.read(), Some(Err(_)));
    let loading = !errored && profiles.is_none();
    let show_rows = profiles.as_ref().is_some_and(|p| !p.is_empty());
    let tags_present: Vec<(String, String)> = profiles.as_deref().map_or_default(list::all_tags);
    let tags_chip = TagsChip::for_tags(&tags_present);
    let filter = show();
    // Last changed and Price only when the server sends them; a remembered
    // key it doesn't send sorts by name until it does.
    let sort_keys = profiles.as_deref().map_or_default(SortBy::offered);
    let shown_sort = sort().within(&sort_keys);
    let shown: Option<Vec<DeckProfile>> = profiles
        .as_deref()
        .map(|p| list::shown(p, &filter, shown_sort));

    rsx! {
        ScreenFrame {
            title: "Decks",
            rows_in: show_rows,
            on_hint: move |()| {
                let mut hint_open = hint_open;
                hint_open.set(true);
            },
            title_tail: rsx! {
                CreateDeckButton { loading, on_create: move |()| on_create(()) }
            },
            div { class: "screen-content",
                // The decks settle into place on a sort, a regroup or a filter.
                div { class: "flex-col web-deck-list deck-list-stack", "data-settle-scope": "", "data-cursor-grid": "",
                    if loading {
                        components::DeckListControlsGhost { group_by: group_by(), sort: sort() }
                    } else if show_rows {
                        DeckListControls {
                            group_by: group_by(),
                            sort: shown_sort,
                            sort_keys,
                            show: filter,
                            tags: tags_present,
                            tags_open: tags_open(),
                            settle: true,
                            tags_fold_class: "deck-tags-fold",
                            on_action: move |action| match action {
                                Action::PickGroupBy(option) => group_by.set(option),
                                Action::PickSort(by) => {
                                    let mut next = sort();
                                    next.by = by;
                                    set_sort(next);
                                }
                                Action::FlipSortDirection => {
                                    let mut next = sort();
                                    next.direction = next.direction.flipped();
                                    set_sort(next);
                                }
                                Action::ShowAll => show.write().clear(),
                                Action::ToggleColor(color) => show.write().toggle_color(color),
                                Action::ToggleTag(key) => show.write().toggle_tag(&key),
                                Action::ToggleTagFold => tags_open.toggle(),
                                Action::Load
                                | Action::Added
                                | Action::Loaded { .. }
                                | Action::Failed { .. }
                                | Action::ToggleGroup(_)
                                | Action::OpenDeck(_)
                                | Action::Create { .. }
                                | Action::Back => {}
                            },
                        }
                    }
                    if errored {
                        ScreenLoadFailed { message: deck_list::LOAD_FAILED, on_retry: move |()| decks.restart() }
                    } else if loading {
                        components::DeckListGhost {}
                    } else if !show_rows {
                        components::DeckListEmpty { on_create: move |()| on_create(()) }
                    } else if let Some(shown) = shown {
                        if shown.is_empty() {
                            components::NoMatch { message: deck_list::NO_MATCH, on_clear: move |()| show.write().clear() }
                        }
                        DeckGroups {
                            groups: list::group(&shown, group_by()),
                            grouped: group_by() != GroupBy::None,
                            folded: collapsed(),
                            on_fold: move |key: String| {
                                let mut set = collapsed.write();
                                if !set.remove(&key) {
                                    set.insert(key);
                                }
                            },
                            on_open: move |deck_id| {
                                opener.record(deck_id, Route::DeckList {});
                                navigator.push(Route::ViewDeck { deck_id, view: None });
                            },
                        }
                    }
                }
            }
            // Where the top bar carries the title, and with it no Create deck button, Create is
            // the action dock's +, pinned bottom right.
            if title_in_header {
                div { class: "action-dock action-dock-right",
                    button {
                        class: if loading { "action-dock-btn ghost-box" } else { "action-dock-btn" },
                        "aria-label": deck_list::CREATE,
                        disabled: loading,
                        onclick: move |_| on_create(()),
                        DockIcon { path: PLUS }
                    }
                }
            }
        }
        DeckListHintDialog { open: hint_open, title_on_page: !title_in_header, tags: tags_chip }
    }
}

#[cfg(test)]
mod tests {
    /// Opening or shutting the Tags fold only grows or shrinks it, so it must not start the
    /// page's settle: a watch would slide the deck rows from where they were while the fold's
    /// height transition is still pushing them, which jitters.
    #[test]
    fn the_tags_fold_never_starts_the_settle() {
        let skipped: Vec<&str> = components::settle::NOT_TRIGGERS
            .split(',')
            .map(str::trim)
            .collect();
        assert!(
            skipped.contains(&".deck-tags-fold"),
            "the settle's non-triggers {skipped:?} leave out the Tags fold"
        );
    }
}
