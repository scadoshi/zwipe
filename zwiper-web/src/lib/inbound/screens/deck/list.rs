//! Decks: every deck the user has, with Group by, Sort, the Show row and its tags,
//! collapsible groups, and Create as the dock's `+` behind its gate. On a keyboard the arrows and
//! `h` `j` `k` `l` walk the decks as laid out, across the groups, and Enter opens one (the shared
//! row cursor).
//!
//! The deck tags fold behind the `Tags` chip as in the app, at every width. On
//! a wide window each group lays its rows out two to a line with larger art.

use std::collections::HashSet;

use components::deck_cursor::use_row_list_cursor;
use components::icons::{DockIcon, PLUS};
use components::{Chip, DeckGroupSection, LoadFailed, Pressable, TOAST_LONG};
use dioxus::prelude::*;
use dioxus_primitives::toast::{ToastOptions, use_toast};
use zwipe_client::{ClientError, ZwipeClient};
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::deck::DeckProfile;
use zwipe_core::domain::deck::deck_tag::deck_tag_label;
use zwipe_ui::deck::list::{self, GroupBy, Show, SortBy};
use zwipe_ui::deck::{card_count, cards_label, command_zone, count_fits, price_label};
use zwipe_ui::screens::deck_list;
use zwipe_ui::telemetry::vocabulary::{DeckScreen, Screen};

use crate::inbound::chrome::authed::use_authed;
use crate::inbound::chrome::ghost::{GhostChipRow, GhostShowRow};
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, open_and_record_hint};
use crate::inbound::chrome::shortcuts::ShortcutsScreen;
use crate::inbound::chrome::shortcuts_sheet::use_offer_shortcuts;
use crate::inbound::router::Route;
use crate::inbound::screens::deck::skeletons::DeckListSkeleton;
use crate::inbound::shell::{DeckOpener, ScreenFrame};
use crate::inbound::telemetry;
use crate::outbound::deck_sort_store::DeckSortStore;
use crate::outbound::session_store::SessionStore;

/// The deck list screen.
#[component]
pub fn DeckList() -> Element {
    telemetry::use_telemetry_screen(Screen::Deck(DeckScreen::List));
    use_offer_shortcuts(ShortcutsScreen::DeckList);
    use_row_list_cursor("decks");
    let navigator = use_navigator();
    let client: Signal<ZwipeClient> = use_context();
    let mut session: Signal<Option<Session>> = use_context();
    let toast = use_toast();
    let authed = use_authed();
    let hint_open = use_signal(|| false);
    let mut hint_fired = use_signal(|| false);

    let mut group_by = use_signal(GroupBy::default);
    // The order Decks was last left in, from browser storage.
    let mut sort = use_signal(|| DeckSortStore::browser().load());
    let mut set_sort = move |next| {
        sort.set(next);
        DeckSortStore::browser().save(next);
    };
    let collapsed: Signal<HashSet<String>> = use_signal(HashSet::new);
    let mut show = use_signal(Show::default);
    let mut tags_open = use_signal(|| false);

    // The user, so the Create gate reads a current verification state. A
    // failure only logs.
    use_hook(move || {
        let Some(current) = session.peek().clone() else {
            return;
        };
        spawn(async move {
            let http = client.peek().clone();
            match http.fetch_user(&current).await {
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

    let mut decks: Resource<Result<Vec<DeckProfile>, ClientError>> =
        use_resource(move || async move {
            authed
                .try_run("load_decks", |c, s| async move {
                    c.fetch_deck_profiles(&s).await
                })
                .await
        });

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

    let on_create = move |_| {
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
            on_hint: move |()| {
                let mut hint_open = hint_open;
                hint_open.set(true);
            },
            div { class: "screen-content",
                // The decks settle into place on a sort, a regroup or a filter.
                div { class: "flex-col web-deck-list deck-list-stack", "data-settle-scope": "", "data-cursor-grid": "",
                    if loading {
                        GhostChipRow { label: 8, chips: vec![4, 6, 5, 3], selected: 0 }
                        GhostChipRow { label: 4, chips: vec![4, 4, 6, 12, 5, 9], selected: 0 }
                        GhostShowRow { art: false }
                    } else if show_rows {
                        div { class: "chip-row", "data-settle": "",
                            span { class: "stat-chip stat-chip-p1 chip-row-label", "Group by" }
                            for option in GroupBy::ALL {
                                Chip {
                                    key: "{option.label()}",
                                    selected: group_by() == option,
                                    onclick: move |_| group_by.set(option),
                                    "{option.label()}"
                                }
                            }
                        }
                        // The key chips pick, the last chip turns the order around.
                        div { class: "chip-row", "data-settle": "",
                            span { class: "stat-chip stat-chip-p1 chip-row-label", {deck_list::SORT} }
                            for by in sort_keys {
                                Chip {
                                    key: "{by.label()}",
                                    selected: shown_sort.by == by,
                                    onclick: move |_| {
                                        let mut next = sort();
                                        next.by = by;
                                        set_sort(next);
                                    },
                                    "{by.label()}"
                                }
                            }
                            Chip {
                                selected: false,
                                onclick: move |_| {
                                    let mut next = sort();
                                    next.direction = next.direction.flipped();
                                    set_sort(next);
                                },
                                "{sort().direction}"
                            }
                        }
                        div { class: "chip-row", "data-settle": "",
                            span { class: "stat-chip stat-chip-p1 chip-row-label", "Show" }
                            Chip {
                                selected: filter.is_all(),
                                onclick: move |_| show.write().clear(),
                                "All"
                            }
                            for color in Color::all() {
                                Chip {
                                    key: "{color.to_short_name()}",
                                    selected: filter.colors.contains(&color),
                                    onclick: move |_| show.write().toggle_color(color),
                                    i {
                                        class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost",
                                        "aria-hidden": "true",
                                    }
                                    span { class: "sr-only", "{color.to_long_name()}" }
                                }
                            }
                            if !tags_present.is_empty() {
                                span { class: "web-deck-tags-fold",
                                    Chip {
                                        selected: tags_open(),
                                        onclick: move |_| tags_open.toggle(),
                                        span {
                                            class: if tags_open() { "chip-fold-arrow expanded" } else { "chip-fold-arrow" },
                                            "\u{25B8}"
                                        }
                                        {deck_list::TAGS}
                                    }
                                    if !tags_open() {
                                        for (key, label) in tags_present.iter().filter(|(key, _)| filter.tags.contains(key)).cloned() {
                                            Chip {
                                                key: "{key}",
                                                selected: true,
                                                onclick: move |_| show.write().toggle_tag(&key),
                                                "{label}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if !tags_present.is_empty() {
                            div { class: if tags_open() { "collapsible open" } else { "collapsible" },
                                div { class: "collapsible-inner",
                                    div { class: "chip-row", "data-settle": "",
                                        for (key, label) in tags_present {
                                            Chip {
                                                key: "{key}",
                                                selected: filter.tags.contains(&key),
                                                onclick: move |_| show.write().toggle_tag(&key),
                                                "{label}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if errored {
                        LoadFailed { message: deck_list::LOAD_FAILED, on_retry: move |()| decks.restart() }
                    } else if loading {
                        DeckListSkeleton {}
                    } else if !show_rows {
                        div { class: "message-empty",
                            span { class: "chip-note", "No decks" }
                        }
                    } else if let Some(shown) = shown {
                        if shown.is_empty() {
                            div { class: "message-empty",
                                span { class: "chip-note", "No decks match" }
                            }
                        }
                        for group in list::group(&shown, group_by()) {
                            DeckGroupSection {
                                key: "{group.key()}",
                                group_key: group.key(),
                                header: group.header.clone(),
                                pips: group.pips.clone(),
                                count: Some(group.decks.len()),
                                collapsed,
                                for profile in group.decks {
                                    DeckRow { key: "{profile.id}", profile }
                                }
                            }
                        }
                    }
                }
            }
            // Create as the action dock's +, pinned bottom right.
            div { class: "action-dock action-dock-right",
                button {
                    class: if loading { "action-dock-btn ghost-box" } else { "action-dock-btn" },
                    "aria-label": "Create",
                    disabled: loading,
                    onclick: on_create,
                    DockIcon { path: PLUS }
                }
            }
        }
        OneTimeHintDialog { hint: OneTimeHint::DeckList, open: hint_open }
    }
}

/// One deck: its command-zone art, name, pips and chips. A click opens it.
#[component]
fn DeckRow(profile: DeckProfile) -> Element {
    let navigator = use_navigator();
    let opener: DeckOpener = use_context();
    let count = card_count(&profile);
    let count_bad = !count_fits(&profile, count);
    let pips = list::identity_colors(&profile);
    let art = command_zone::art(&profile).into_iter().map(str::to_owned);
    let deck_id = profile.id;
    rsx! {
        Pressable {
            class: "card-row deck-row row-enter",
            settle_key: deck_id.to_string(),
            row: deck_id.to_string(),
            onpress: move |()| {
                opener.record(deck_id, Route::DeckList {});
                navigator.push(Route::ViewDeck { deck_id, view: None });
            },
            div { class: "deck-list-row",
                for url in art {
                    img {
                        key: "{url}",
                        class: "deck-row-art-img",
                        src: "{url}",
                        loading: "lazy",
                        draggable: false,
                        alt: "",
                    }
                }
                // The name, then the chips flowing after it, in one column beside the art.
                div { class: "deck-row-text",
                    h2 { class: "font-light text-base tracking-wide deck-list-name",
                        "{profile.name}"
                    }
                    // The pips, the count and the chips follow the name on its line.
                    div { class: "deck-row-chips",
                        if !pips.is_empty() {
                            span { class: "identity-pips",
                                for color in pips {
                                    i {
                                        key: "{color.to_short_name()}",
                                        class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost",
                                    }
                                }
                            }
                        }
                        // "1 card" for one, "{count} cards" otherwise.
                        span {
                            class: if count_bad { "stat-chip stat-chip-warning" } else { "stat-chip" },
                            {cards_label(count)}
                        }
                        if let Some(price) = price_label(&profile) {
                            span { class: "stat-chip stat-chip-money", "{price}" }
                        }
                        if let Some(format) = profile.format {
                            span { class: "stat-chip stat-chip-p3", "{format.display_name()}" }
                        }
                        if let Some(power) = profile.power_level {
                            span { class: "stat-chip stat-chip-p5", "{power.display_name()}" }
                        }
                        for name in [
                            profile.commander_name.clone(),
                            profile.partner_commander_name.clone(),
                            profile.background_name.clone(),
                            profile.signature_spell_name.clone(),
                        ]
                            .into_iter()
                            .flatten()
                        {
                            span { class: "stat-chip stat-chip-p3", "{name}" }
                        }
                        for tag in profile.tags.iter() {
                            span { key: "{tag}", class: "stat-chip stat-chip-muted", "{deck_tag_label(tag)}" }
                        }
                        for tag in profile.other_tags.iter() {
                            span { key: "{tag}", class: "stat-chip stat-chip-p5", "{tag.display_name()}" }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// The bodies of every rule in web.css whose selector names `selector`.
    fn rules_for(selector: &str) -> Vec<&'static str> {
        include_str!("../../../../../assets/web.css")
            .split('}')
            .filter_map(|rule| rule.split_once('{'))
            .filter(|(head, _)| head.contains(selector))
            .map(|(_, body)| body)
            .collect()
    }

    #[test]
    fn the_tags_fold_chip_shows_at_every_width() {
        let rules = rules_for(".web-deck-tags-fold");
        assert!(!rules.is_empty(), "web.css has no rule for the fold chip");
        assert!(
            rules.iter().all(|body| !body.contains("display: none")),
            "a web.css rule hides the Tags fold chip: {rules:?}"
        );
    }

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
            skipped.contains(&".web-deck-tags-fold"),
            "the settle's non-triggers {skipped:?} leave out the Tags fold"
        );
    }
}
