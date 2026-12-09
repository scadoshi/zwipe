//! One deck on the Decks list, which the app and the web draw: the command zone's art at the
//! left, then the name and its color identity pips on the first line, and the chips on the
//! second in a fixed order: the format, one chip per command zone card, the count toward the
//! format's target, the price. A press opens the deck.

use dioxus::prelude::*;
use zwipe_core::domain::deck::DeckProfile;
use zwipe_ui::deck::list::identity_colors;
use zwipe_ui::deck::{card_count, command_zone, count_fits, count_toward_target, price_label};

use crate::Pressable;

/// The deck's entry. `settle_key` and `row` name it for the page's settling and the keyboard
/// cursor where the host has them.
#[component]
pub fn DeckEntry(
    profile: DeckProfile,
    onopen: EventHandler,
    #[props(default, into)] settle_key: Option<String>,
    #[props(default, into)] row: Option<String>,
) -> Element {
    let count = card_count(&profile);
    let count_class = if count_fits(&profile, count) {
        "stat-chip"
    } else {
        "stat-chip stat-chip-warning"
    };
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
            onpress: move |()| onopen.call(()),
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
                            span { class: "stat-chip stat-chip-p3", "{format.display_name()}" }
                        }
                        for name in zone {
                            span { key: "{name}", class: "stat-chip stat-chip-p3", "{name}" }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[component]
    fn Entry(profile: DeckProfile) -> Element {
        rsx! { DeckEntry { profile, onopen: |()| {} } }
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

    #[test]
    fn a_full_deck_counts_without_the_warning() {
        let html = render(profile("commander", 100));
        assert!(html.contains(">100/100 cards<"), "{html}");
        assert!(!html.contains("stat-chip-warning"), "{html}");
    }
}
