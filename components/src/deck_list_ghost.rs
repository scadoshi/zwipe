//! The deck list while it loads, which the app and the web draw: the `All` group in its live
//! classes, its header the live box with the arrow and title drawn invisible, over five ghost
//! rows. Each row is the live tile: the art as a ghost box, the name as ghost bars wrapping where
//! a loaded name does, then the pips and chips in their own boxes, drawn invisible.

use dioxus::prelude::*;

/// A row's chips after its pips: the card count in the bare chip's tone, the price, the format,
/// then the commander's name, each as `(tone class, words as wide as a loaded chip's)`, so they
/// wrap where a loaded row's do.
const ROW_CHIPS: [(&str, &str); 4] = [
    ("", "100 cards"),
    ("stat-chip-money", "$000.00"),
    ("stat-chip-p3", "Commander"),
    ("stat-chip-p3", "Atraxa, Praetors' Voice"),
];

/// The rows' names, each its words' widths in characters, varied so the list reads like mixed
/// decks, each wrapping to two lines on a phone as a commander deck's name does.
const NAMES: [&[u8]; 5] = [
    &[11, 10, 6, 2],
    &[7, 3, 9, 8],
    &[8, 2, 3, 8, 2],
    &[9, 6, 10],
    &[5, 7, 4, 9],
];

/// The deck list's `All` group while the decks load.
#[component]
pub fn DeckListGhost() -> Element {
    rsx! {
        div { class: "card-group deck-group", "aria-hidden": "true",
            div { class: "card-group-header group-collapsible expanded skeleton-deck-list-header ghost-box",
                span { class: "card-row-arrow", "\u{25b8}" }
                span { "All (0)" }
            }
            div { class: "collapsible open",
                div { class: "collapsible-inner",
                    for (i, words) in NAMES.into_iter().enumerate() {
                        div { key: "{i}", class: "card-row deck-row",
                            div { class: "deck-list-row",
                                div { class: "skeleton-bar skeleton-deck-list-art" }
                                div { class: "deck-row-text",
                                    h2 { class: "font-light text-base tracking-wide deck-list-name",
                                        for (j, chars) in words.iter().enumerate() {
                                            span { key: "{j}", class: "skeleton-bar ghost-text", style: "width: {chars}ch;" }
                                            " "
                                        }
                                    }
                                    div { class: "deck-row-chips",
                                        span { class: "identity-pips ghost-box",
                                            i { class: "ms ms-w ms-cost" }
                                            i { class: "ms ms-u ms-cost" }
                                        }
                                        for (tone, words) in ROW_CHIPS {
                                            span { key: "{words}", class: "stat-chip ghost-box {tone}", span { {words} } }
                                        }
                                    }
                                }
                            }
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

    fn render(component: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(component);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_list_ghost_is_five_live_rows_with_every_chip_a_ghost_box() {
        let html = render(DeckListGhost);
        assert_eq!(
            html.matches("class=\"card-row deck-row\"").count(),
            NAMES.len(),
            "{html}"
        );
        assert_eq!(
            html.matches("class=\"stat-chip ghost-box").count(),
            NAMES.len() * ROW_CHIPS.len(),
            "{html}"
        );
        assert!(!html.contains("web-ghost"), "{html}");
    }
}
