//! What a Settings choice changes, drawn under its buttons: Game colors' mana pips and rarity
//! tags, and Foil effect's two example cards.
//!
//! A preview takes no press, and eases from one value of its setting to the other
//! (`assets/screens/screens-b.css` and `assets/magic.css`). While the settings load it is gray
//! shapes in the same places.

use dioxus::prelude::*;
use zwipe_core::domain::card::card_finish::CardFinish;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::card::scryfall_data::rarity::Rarity;
use zwipe_core::domain::user::settings::FoilEffect;
use zwipe_ui::card::finish::Finish;
use zwipe_ui::screens::config;

use crate::card_tilt::use_card_tilt;
use crate::{CardSheen, SheenMotion};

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

/// The example card's image: Sol Ring as Limited Edition Beta printed it.
const EXAMPLE_IMAGE: &str = "https://cards.scryfall.io/normal/front/c/0/c0fb91ec-20a8-4c13-9469-18885b1ecca3.jpg?1783948600";

/// Foil effect's preview: the example card as a foil and as an etched foil, side by side, each
/// under its shine while `effect` is on and plain while it is off. With `ghost`, the settings
/// loading, both are gray shapes. A mouse over a card leans it ([`crate::card_tilt`]).
#[component]
pub(crate) fn FoilPreview(effect: FoilEffect, ghost: bool) -> Element {
    use_card_tilt();
    rsx! {
        div { class: "settings-preview foil-preview",
            for finish in [CardFinish::Foil, CardFinish::Etched] {
                FoilExample { key: "{finish.as_str()}", finish, effect, ghost }
            }
        }
    }
}

/// One example card over its finish's name. Its gray shape stays until the image has loaded, and
/// for good where the image can't load.
#[component]
fn FoilExample(finish: CardFinish, effect: FoilEffect, ghost: bool) -> Element {
    let mut loaded = use_signal(|| false);
    let mut failed = use_signal(|| false);
    let shine = match effect {
        FoilEffect::On => Finish::from(finish),
        FoilEffect::Off => Finish::Matte,
    };
    let name = finish.label();
    rsx! {
        figure { class: "foil-example",
            // The box the lean is measured against, which the card's own turn never moves.
            div {
                span { class: if loaded() { "foil-example-face loaded" } else { "foil-example-face" },
                    span { class: "foil-example-ghost skeleton-bar" }
                    if !ghost && !failed() {
                        img {
                            src: EXAMPLE_IMAGE,
                            alt: config::FOIL_EXAMPLE,
                            draggable: false,
                            onload: move |_| loaded.set(true),
                            onerror: move |_| failed.set(true),
                        }
                        CardSheen { finish: shine, motion: SheenMotion::Drift }
                    }
                }
            }
            figcaption {
                if ghost {
                    span { class: "ghost-box", {name} }
                } else {
                    {name}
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

    #[test]
    fn the_example_cards_shine_only_while_the_foil_effect_is_on() {
        let html =
            |effect| dioxus_ssr::render_element(rsx! { FoilPreview { effect, ghost: false } });
        let on = html(FoilEffect::On);
        for part in [
            r#"data-finish="foil""#,
            r#"data-finish="etched""#,
            "<figcaption>Foil<",
            "<figcaption>Etched<",
        ] {
            assert_eq!(on.matches(part).count(), 1, "{part} in {on}");
        }
        assert_eq!(on.matches(r#"data-motion="drift""#).count(), 2, "{on}");
        let off = html(FoilEffect::Off);
        assert!(!off.contains(r#"data-lit="on""#), "{off}");
        assert_eq!(off.matches("<img").count(), 2, "{off}");
    }

    #[test]
    fn loading_example_cards_are_shapes_with_no_image() {
        let html = dioxus_ssr::render_element(rsx! {
            FoilPreview { effect: FoilEffect::On, ghost: true }
        });
        assert_eq!(html.matches("foil-example-ghost").count(), 2, "{html}");
        assert!(!html.contains("<img"), "{html}");
        assert!(!html.contains("card-sheen"), "{html}");
    }
}
