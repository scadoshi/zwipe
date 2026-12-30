//! What a Settings choice changes, drawn under its buttons: Game colors' mana pips and rarity
//! tags.
//!
//! A preview only shows. It takes no press and no hover, and its look follows the setting as the
//! page wears it, easing from one value to the other (`assets/screens/screens-b.css`). While the
//! settings load it is gray shapes in the same places.

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::card::scryfall_data::rarity::Rarity;
use zwipe_ui::screens::config;

/// The rarities Game colors shows, the four a pack holds.
const RARITIES: [Rarity; 4] = [
    Rarity::Common,
    Rarity::Uncommon,
    Rarity::Rare,
    Rarity::Mythic,
];

/// Game colors' preview: the six mana pips, then the four rarity tags, in the colors the page
/// wears. A screen reader reads one label for all of it. With `ghost`, the settings loading,
/// every pip and tag is a gray shape.
#[component]
pub(crate) fn GameColorsPreview(ghost: bool) -> Element {
    let symbols = Color::all()
        .map(|color| color.to_short_name().to_lowercase())
        .into_iter()
        .chain(["c".to_owned()]);
    rsx! {
        div {
            class: "settings-preview game-colors-preview",
            role: "img",
            "aria-label": config::GAME_COLORS_PREVIEW,
            span { class: "card-row-colors",
                for symbol in symbols {
                    if ghost {
                        span { key: "{symbol}", class: "game-colors-pip-ghost ghost-box" }
                    } else {
                        i { key: "{symbol}", class: "ms ms-{symbol} ms-cost" }
                    }
                }
            }
            span { class: "game-colors-tags",
                for rarity in RARITIES.map(|rarity| rarity.to_long_name()) {
                    if ghost {
                        span { key: "{rarity}", class: "ghost-box detail-chip", "{rarity}" }
                    } else {
                        span {
                            key: "{rarity}",
                            class: "detail-chip detail-chip-rarity",
                            "data-rarity": rarity.to_lowercase(),
                            "{rarity}"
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

    #[test]
    fn game_colors_shows_six_pips_then_four_rarities_under_one_label() {
        let html = dioxus_ssr::render_element(rsx! { GameColorsPreview { ghost: false } });
        let places: Vec<Option<usize>> = ["ms-w ", "ms-u ", "ms-b ", "ms-r ", "ms-g ", "ms-c "]
            .into_iter()
            .chain([">Common<", ">Uncommon<", ">Rare<", ">Mythic<"])
            .map(|part| html.find(part))
            .collect();
        assert!(places.iter().all(Option::is_some), "{places:?} in {html}");
        assert!(places.is_sorted(), "{places:?} in {html}");
        assert_eq!(html.matches("aria-label").count(), 1, "{html}");
        assert!(!html.contains("<button"), "nothing to press: {html}");
    }

    #[test]
    fn loading_game_colors_keeps_every_place_and_shows_no_color() {
        let html = dioxus_ssr::render_element(rsx! { GameColorsPreview { ghost: true } });
        assert_eq!(html.matches("ghost-box").count(), 10, "{html}");
        assert!(!html.contains("ms-cost"), "{html}");
        assert!(!html.contains("data-rarity"), "{html}");
    }
}
