//! The deck page's head while the deck loads: the name's words, the facts and the featured
//! cards as ghosts.

use dioxus::prelude::*;
use zwipe_core::domain::card::Card;

use crate::GhostText;
use crate::deck_page::use_deck_head_tail_wrap;
use crate::featured_strip::FeaturedStrip;

/// The word widths, in ch, a [`GhostWords`] cycles through.
const GHOST_WORD_CHARS: [u16; 9] = [5, 3, 7, 4, 6, 2, 8, 4, 5];

/// Running text about `chars` characters long, as word-sized bars that wrap
/// where the text's words would.
#[component]
pub fn GhostWords(chars: u16) -> Element {
    let mut words = Vec::new();
    let mut total = 0u16;
    for width in GHOST_WORD_CHARS.iter().copied().cycle() {
        if total >= chars {
            break;
        }
        words.push(width);
        total = total.saturating_add(width).saturating_add(1);
    }
    rsx! {
        for (i, chars) in words.into_iter().enumerate() {
            GhostText { key: "{i}", chars }
            " "
        }
    }
}

/// The phone head's name ghost, in characters: a typical deck name, a commander's, which leaves
/// no room on its line for the `?` and dots after it, so they wrap under it as they load.
const PHONE_TITLE_CHARS: u16 = 22;

/// The wide head's name ghost, in characters.
const WIDE_TITLE_CHARS: u16 = 24;

/// The facts' chip ghosts as a commander deck in the building loads them: its count short of the
/// format's size, the format, the commander's name, the price and the warnings, each a tone and
/// a width in characters.
const FACT_GHOSTS: [(&str, u16); 5] = [
    ("stat-chip stat-chip-warning", 12),
    ("stat-chip", 9),
    ("stat-chip stat-chip-zone", 29),
    ("stat-chip stat-chip-money", 7),
    ("stat-chip stat-chip-warning", 10),
];

/// The featured cards' ghosts, each its name and role chips' widths: the commander and the MVP
/// a commander deck shows, so on a phone they share the row at the size loaded cards take.
const FEATURED_GHOSTS: [(u16, u16); 2] = [(15, 9), (13, 3)];

/// The head: the deck name's words with its `?` and dots after them, over the facts as chips in
/// their loaded colors, the commander's at a commander name's width, then the featured cards with
/// their name and role chips. On a `phone` the name is a commander's length, and the featured
/// cards are the strip's own ghost under the head, three cards from the row's left at the
/// strip's height, which holds one row however many cards the deck features. Without `featured` there are no featured cards.
/// `switch` sits between the head and the strip, where the loaded page puts its view switch.
#[component]
pub fn DeckHeadGhost(
    phone: bool,
    #[props(default = true)] featured: bool,
    #[props(default)] switch: Option<Element>,
) -> Element {
    use_deck_head_tail_wrap();
    let title_chars = if phone {
        PHONE_TITLE_CHARS
    } else {
        WIDE_TITLE_CHARS
    };
    rsx! {
        div { class: "deck-head",
            div { class: "deck-head-text",
                div { class: "deck-head-title-row",
                    // The loaded name's own boxes: its words, then the `?` and dots as one unit
                    // that wraps where the loaded tail would.
                    div { class: "deck-head-name",
                        div { class: "deck-head-title", GhostWords { chars: title_chars } }
                        wbr {}
                        div { class: "deck-head-name-tail",
                            span { class: "info-button ghost-box", "?" }
                            crate::MoreMenuGhost {}
                        }
                    }
                }
                div { class: "deck-head-meta",
                    for (i, (class, chars)) in FACT_GHOSTS.into_iter().enumerate() {
                        span { key: "{i}", class: "{class} ghost-box", GhostText { chars } }
                    }
                }
            }
            if !phone && featured {
                FeaturedRowGhost {}
            }
        }
        {switch}
        if phone && featured {
            FeaturedStrip { cards: Vec::new(), loaded: false, ghost: true, on_tap: move |_: Card| {} }
        }
    }
}

/// The wide page's featured row while the deck loads: the commander's and the MVP's cards with
/// their name and role chips, in the loaded row's own elements.
#[component]
pub fn FeaturedRowGhost() -> Element {
    rsx! {
        div { class: "deck-head-featured",
            for (i, (name, role)) in FEATURED_GHOSTS.into_iter().enumerate() {
                div { key: "{i}", class: "deck-head-card",
                    div { class: "deck-head-card-image",
                        div { class: "skeleton-bar deck-head-card-ghost" }
                    }
                    div { class: "deck-head-card-chips",
                        span { class: "stat-chip deck-head-card-name ghost-box", GhostText { chars: name } }
                        span { class: "stat-chip deck-head-card-role-zone ghost-box", GhostText { chars: role } }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod head_tests {
    use dioxus::dioxus_core::NoOpMutations;

    use super::*;

    /// Renders `app` once.
    fn render(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_phone_head_ghosts_one_name_line_and_the_strip_under_it() {
        let html = render(|| rsx! { DeckHeadGhost { phone: true } });
        assert!(
            !html.contains("deck-head-featured"),
            "no wide featured row: {html}"
        );
        let head_end = html.find(r#"<section class="deck-featured""#);
        assert!(
            head_end.is_some_and(|at| html
                .get(..at)
                .is_some_and(|head| head.contains("deck-head-meta"))),
            "the strip's ghost follows the head, as the loaded strip does: {html}"
        );
        assert_eq!(
            html.matches("deck-featured-card").count(),
            3,
            "three cards at the strip's height: {html}"
        );
    }

    #[test]
    fn the_phone_head_ghosts_its_view_switch_between_the_head_and_the_strip() {
        let html = render(|| {
            rsx! {
                DeckHeadGhost {
                    phone: true,
                    switch: rsx! {
                        crate::DeckViewSwitchGhost { shown: zwipe_ui::deck::view::DeckView::Cards }
                    },
                }
            }
        });
        let meta = html.find("deck-head-meta").expect("the head's chips");
        let switch = html.find("deck-page-switch").expect("the switch's ghost");
        let strip = html
            .find(r#"<section class="deck-featured""#)
            .expect("the strip's ghost");
        assert!(meta < switch && switch < strip, "{html}");
        assert!(
            html.contains(r#"class="chip-row deck-page-switch" aria-hidden="true""#),
            "a ghost, nothing live: {html}"
        );
    }

    #[test]
    fn the_wide_featured_row_ghosts_two_cards_alone() {
        let html = render(|| rsx! { FeaturedRowGhost {} });
        assert!(
            html.starts_with(r#"<div class="deck-head-featured""#),
            "{html}"
        );
        assert_eq!(
            html.matches(r#"class="deck-head-card""#).count(),
            2,
            "{html}"
        );
        assert!(!html.contains("deck-head-meta"), "{html}");
    }

    #[test]
    fn the_wide_head_ghosts_its_featured_row_inside_the_head() {
        let html = render(|| rsx! { DeckHeadGhost { phone: false } });
        assert!(html.contains("deck-head-featured"), "{html}");
        assert!(!html.contains("deck-featured-row"), "{html}");
    }
}
