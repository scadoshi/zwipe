//! One deck on the Decks list, which the app and the web draw: the command zone's art at the
//! left, then the name and its color identity pips on the first line, and the chips on the
//! second in a fixed order: the format, one chip per command zone card, the count toward the
//! format's target, the price. A press opens the deck. [`DeckGroups`] lays the entries out.

use std::collections::HashSet;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::deck::DeckProfile;
use zwipe_ui::deck::list::{DeckGroup, identity_colors};
use zwipe_ui::deck::{card_count, command_zone, count_fits, count_toward_target, price_label};

use crate::{GroupFold, Pressable};

/// A deck's card count chip, wherever it shows: marked while the count is under or over what the
/// format allows.
pub(crate) const fn count_class(off_size: bool) -> &'static str {
    if off_size {
        "stat-chip stat-chip-warning"
    } else {
        "stat-chip"
    }
}

/// The deck's entry. `settle_key` and `row` name it for the page's settling and the keyboard
/// cursor where the host has them.
#[component]
pub fn DeckEntry(
    profile: DeckProfile,
    on_open: EventHandler,
    #[props(default, into)] settle_key: Option<String>,
    #[props(default, into)] row: Option<String>,
) -> Element {
    let count = card_count(&profile);
    let count_class = count_class(!count_fits(&profile, count));
    let count = count_toward_target(&profile, count);
    let price = price_label(&profile);
    let pips = identity_colors(&profile);
    let zone = [
        &profile.commander_name,
        &profile.partner_commander_name,
        &profile.background_name,
        &profile.signature_spell_name,
    ]
    .into_iter()
    .flatten()
    .cloned()
    .collect::<Vec<String>>();
    rsx! {
        Pressable {
            class: "card-row deck-row row-enter",
            settle_key,
            row,
            onpress: move |()| on_open.call(()),
            div { class: "deck-list-row",
                // Two crops (a pair of partners, or oathbreaker and signature spell) sit one
                // after another.
                for url in command_zone::art(&profile) {
                    img {
                        key: "{url}",
                        class: "deck-row-art-img",
                        src: "{url}",
                        loading: "lazy",
                        draggable: false,
                        alt: "",
                    }
                }
                div { class: "deck-row-text",
                    div { class: "deck-row-title",
                        h3 { class: "deck-list-name", "{profile.name}" }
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
                    }
                    div { class: "deck-row-chips",
                        if let Some(format) = profile.format {
                            span { class: "stat-chip stat-chip-muted", "{format.display_name()}" }
                        }
                        for name in zone {
                            span { key: "{name}", class: "stat-chip stat-chip-zone", "{name}" }
                        }
                        span { class: count_class, "{count}" }
                        if let Some(price) = price {
                            span { class: "stat-chip stat-chip-money", "{price}" }
                        }
                    }
                }
            }
        }
    }
}

/// The Decks list's entries in `groups`: each group folded under its heading (a color group reads
/// as its pips and count alone), shut while `folded` holds its key, or with `grouped` off the
/// rows alone in a group's grid with no heading. A heading's press calls `on_fold` with the
/// group's key; an entry's press calls `on_open` with its deck.
#[component]
pub fn DeckGroups(
    groups: Vec<DeckGroup>,
    grouped: bool,
    folded: HashSet<String>,
    on_fold: EventHandler<String>,
    on_open: EventHandler<Uuid>,
) -> Element {
    let entry = move |profile: DeckProfile| {
        let deck_id = profile.id;
        rsx! {
            DeckEntry {
                key: "{deck_id}",
                profile,
                settle_key: deck_id.to_string(),
                row: deck_id.to_string(),
                on_open: move |()| on_open.call(deck_id),
            }
        }
    };
    if !grouped {
        return rsx! {
            DeckUngrouped {
                for profile in groups.into_iter().flat_map(|group| group.decks) {
                    {entry(profile)}
                }
            }
        };
    }
    rsx! {
        for group in groups {
            {
                let key = group.key();
                let open = !folded.contains(&key);
                rsx! {
                    GroupFold {
                        key: "{key}",
                        title: group.header,
                        pips: group.pips,
                        count: group.decks.len(),
                        class: "deck-group row-enter",
                        open,
                        on_toggle: move |()| on_fold.call(key.clone()),
                        for profile in group.decks {
                            {entry(profile)}
                        }
                    }
                }
            }
        }
    }
}

/// The Decks list's rows with no group heading, in a group's grid, as Group by None draws them;
/// a `ghost` list is hidden from assistive tech.
#[component]
pub fn DeckUngrouped(#[props(default)] ghost: bool, children: Element) -> Element {
    rsx! {
        div { class: "deck-group deck-ungrouped", "aria-hidden": ghost.then_some("true"),
            div { class: "deck-fold-body",
                div { class: "deck-fold-inner", {children} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::card::scryfall_data::colors::Color;

    use super::*;

    #[component]
    fn Entry(profile: DeckProfile) -> Element {
        rsx! { DeckEntry { profile, on_open: |()| {} } }
    }

    fn render(profile: DeckProfile) -> String {
        let mut dom = VirtualDom::new_with_props(Entry, EntryProps { profile });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn profile(format: &str, card_count: i64) -> DeckProfile {
        serde_json::from_value(serde_json::json!({
            "id": uuid::Uuid::nil(),
            "name": "Healer 11",
            "commander_id": null,
            "partner_commander_id": null,
            "background_id": null,
            "signature_spell_id": null,
            "format": format,
            "land_target": null,
            "price_target": null,
            "price_target_currency": null,
            "user_id": uuid::Uuid::nil(),
            "card_count": card_count,
            "commander_name": "Tymna the Weaver",
            "partner_commander_name": "Thrasios, Triton Hero",
            "background_name": null,
            "signature_spell_name": null,
            "color_identity": ["W", "U", "B", "G"],
        }))
        .unwrap()
    }

    /// The chips run format, the command zone one card each, then the count toward the target.
    #[test]
    fn the_chips_keep_the_decided_order() {
        let html = render(profile("commander", 98));
        let at = |needle: &str| {
            html.find(needle)
                .unwrap_or_else(|| panic!("{needle}: {html}"))
        };
        assert!(at(">Commander<") < at(">Tymna the Weaver<"), "{html}");
        assert!(
            at(">Tymna the Weaver<") < at(">Thrasios, Triton Hero<"),
            "{html}"
        );
        assert!(
            at(">Thrasios, Triton Hero<") < at(">98/100 cards<"),
            "{html}"
        );
        assert!(
            html.contains("<h3 class=\"deck-list-name\">Healer 11</h3>"),
            "{html}"
        );
        assert!(html.contains("stat-chip stat-chip-warning"), "{html}");
    }

    fn render_groups(grouped: bool, folded: &[&str]) -> String {
        #[component]
        fn Groups(grouped: bool, folded: HashSet<String>) -> Element {
            let groups = vec![
                DeckGroup {
                    header: "Commander".to_string(),
                    pips: None,
                    decks: vec![profile("commander", 100)],
                },
                DeckGroup {
                    header: String::new(),
                    pips: Some(vec![Color::White]),
                    decks: vec![profile("commander", 100)],
                },
            ];
            rsx! { DeckGroups { groups, grouped, folded, on_fold: |_| {}, on_open: |_| {} } }
        }
        let folded = folded.iter().map(ToString::to_string).collect();
        let mut dom = VirtualDom::new_with_props(Groups, GroupsProps { grouped, folded });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// Ungrouped, the rows sit in one wrapper with no heading.
    #[test]
    fn ungrouped_is_one_wrapper_with_no_heading() {
        let html = render_groups(false, &[]);
        assert_eq!(html.matches("deck-ungrouped").count(), 1, "{html}");
        assert!(!html.contains("group-heading"), "{html}");
    }

    /// A folded key draws its fold shut, and only that one.
    #[test]
    fn a_folded_key_shuts_its_fold() {
        let html = render_groups(true, &["Commander"]);
        assert_eq!(html.matches("aria-expanded=\"false\"").count(), 1, "{html}");
        assert_eq!(html.matches("aria-expanded=\"true\"").count(), 1, "{html}");
        let shut = html
            .find("\"deck-fold folded deck-group")
            .expect("a shut fold");
        let open = html.find("\"deck-fold deck-group").expect("an open fold");
        assert!(
            shut < open,
            "the first group, Commander, is the shut one: {html}"
        );
    }

    /// A color group reads as its pips and count alone: its title is empty.
    #[test]
    fn a_color_group_has_no_title() {
        let html = render_groups(true, &[]);
        assert_eq!(
            html.matches("class=\"card-group-label\"").count(),
            1,
            "{html}"
        );
        assert!(
            html.contains("<span class=\"card-group-label\">Commander</span>"),
            "{html}"
        );
    }

    #[test]
    fn a_full_deck_counts_without_the_warning() {
        let html = render(profile("commander", 100));
        assert!(html.contains(">100/100 cards<"), "{html}");
        assert!(!html.contains("stat-chip-warning"), "{html}");
    }
}
