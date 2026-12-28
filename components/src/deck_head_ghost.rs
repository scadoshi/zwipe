//! The deck page's head while the deck loads: the name's words, the facts and the featured
//! cards as ghosts.

use dioxus::prelude::*;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::deck::DeckProfile;

use crate::deck_page::DeckFacts;
use crate::featured_strip::FeaturedStrip;
use crate::known_decks::KnownDeck;
use crate::{GhostText, deck_entry};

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
    let count = words.len();
    rsx! {
        for (i, chars) in words.into_iter().enumerate() {
            GhostText { key: "{i}", chars }
            if i.saturating_add(1) < count {
                " "
            }
        }
    }
}

/// `text`'s own shape: a bar as wide as each of its words, wrapping where the words would. Where
/// the text's letters are spaced, its sheet sets that space on the bars as `--ghost-tracking`.
#[component]
pub fn GhostPhrase(text: String) -> Element {
    let count = text.split_whitespace().count();
    rsx! {
        for (i, word) in text.split_whitespace().enumerate() {
            span {
                key: "{i}",
                class: "skeleton-bar ghost-text",
                style: "width: calc({word.chars().count()} * (1ch + var(--ghost-tracking, 0em)))",
            }
            if i.saturating_add(1) < count {
                " "
            }
        }
    }
}

/// The phone head's name ghost, in characters: a name that leaves room on its line for the `?`
/// and dots after it.
const PHONE_TITLE_CHARS: u16 = 15;

/// The wide head's name ghost, in characters.
const WIDE_TITLE_CHARS: u16 = 24;

/// The facts' chip ghosts as a commander deck in the building loads them: its count short of the
/// format's size, the format, the commander's name and the price, each a tone and a width in
/// characters. On a phone they take two lines, as most decks' chips do.
const FACT_GHOSTS: [(&str, u16); 4] = [
    ("stat-chip stat-chip-warning", 12),
    ("stat-chip", 9),
    ("stat-chip stat-chip-zone", 22),
    ("stat-chip stat-chip-money", 7),
];

/// The chips `profile`'s own facts take, each a class and its text: its count, format, power
/// level, command zone, tags and price, and one warning when the count is off its format's size.
fn known_facts(profile: &DeckProfile) -> Vec<(&'static str, String)> {
    let currency = profile.price_target_currency.unwrap_or_default();
    let facts = DeckFacts::of_profile(profile, None, currency);
    let muted = "stat-chip stat-chip-muted";
    let mut chips = vec![(
        deck_entry::count_class(facts.off_size),
        zwipe_ui::deck::count_toward_size(facts.format, facts.cards),
    )];
    chips.extend(facts.format.map(|f| (muted, f.display_name().to_owned())));
    chips.extend(
        facts
            .power_level
            .map(|p| (muted, p.display_name().to_owned())),
    );
    let zone = facts.zone_names.into_iter();
    chips.extend(zone.map(|name| ("stat-chip stat-chip-zone", name)));
    chips.extend(facts.tags.into_iter().map(|tag| (muted, tag)));
    chips.extend(facts.other_tags.into_iter().map(|tag| ("stat-chip", tag)));
    let price = zwipe_ui::deck::price_label(profile);
    chips.extend(price.map(|price| ("stat-chip stat-chip-money", price)));
    let warning = facts
        .off_size
        .then(|| zwipe_ui::deck::warnings_label(1))
        .flatten();
    chips.extend(warning.map(|line| ("stat-chip stat-chip-warning", line)));
    chips
}

/// The featured cards' ghosts, each its role chip's width: the commander and the MVP a commander
/// deck shows.
const FEATURED_GHOSTS: [u16; 2] = [9, 3];

/// The head: the deck name's words with its `?` and dots after them, over the facts as chips in
/// their loaded colors, the commander's at a commander name's width, then the featured cards with
/// their role chips. On a `phone` the name and its buttons share one line, and the featured
/// cards are the strip's own ghost under the head, three cards from the row's left at the
/// strip's height, which holds one row however many cards the deck features. Without `featured` there are no featured cards.
/// `switch` sits between the head and the strip, where the loaded page puts its view switch.
/// With the deck `known` from a list or an earlier visit, the name and the chips take that deck's
/// own shape, so nothing under them moves as the deck lands.
#[component]
pub fn DeckHeadGhost(
    phone: bool,
    #[props(default = true)] featured: bool,
    #[props(default)] switch: Option<Element>,
    #[props(default)] known: Option<KnownDeck>,
) -> Element {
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
                    // beside the last of them.
                    div { class: "deck-head-name",
                        div { class: "deck-head-title",
                            if let Some(known) = &known {
                                GhostPhrase { text: known.profile.name.to_string() }
                            } else {
                                GhostWords { chars: title_chars }
                            }
                        }
                        div { class: "deck-head-name-tail",
                            span { class: "info-button ghost-box", "?" }
                            crate::MoreMenuGhost {}
                        }
                    }
                }
                div { class: "deck-head-meta",
                    if let Some(known) = &known {
                        for (i, (class, text)) in known_facts(&known.profile).into_iter().enumerate() {
                            span { key: "{i}", class: "{class} ghost-box", GhostPhrase { text } }
                        }
                    } else {
                        for (i, (class, chars)) in FACT_GHOSTS.into_iter().enumerate() {
                            span { key: "{i}", class: "{class} ghost-box", GhostText { chars } }
                        }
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
/// their role chips, in the loaded row's own elements.
#[component]
pub fn FeaturedRowGhost() -> Element {
    rsx! {
        div { class: "deck-head-featured",
            for (i, role) in FEATURED_GHOSTS.into_iter().enumerate() {
                div { key: "{i}", class: "deck-head-card",
                    div { class: "deck-head-card-image",
                        div { class: "skeleton-bar deck-head-card-ghost" }
                    }
                    div { class: "deck-head-card-chips",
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

    /// How many lines boxes this wide take in a row this wide, 8px apart.
    fn lines(widths: &[f32], row: f32) -> usize {
        const GAP: f32 = 8.0;
        let mut ends: Vec<f32> = Vec::new();
        for width in widths {
            match ends.last_mut() {
                Some(end) if *end + GAP + width <= row => *end += GAP + width,
                _ => ends.push(*width),
            }
        }
        ends.len()
    }

    #[test]
    fn the_phone_head_is_one_name_line_over_two_lines_of_chips() {
        // A 12px chip character and the chip's padding, a 21px bold name character, and the `?`
        // and dots with the gap before them, in px.
        const CHIP_CHAR: f32 = 7.2;
        const CHIP_PADDING: f32 = 14.0;
        const NAME_CHAR: f32 = 13.0;
        const NAME_TAIL: f32 = 68.0;
        let chips = FACT_GHOSTS.map(|(_, chars)| f32::from(chars) * CHIP_CHAR + CHIP_PADDING);
        // The words go on until they hold the characters asked for, so the name can run up to
        // its longest word past them.
        let name = f32::from(PHONE_TITLE_CHARS + 2) * NAME_CHAR + NAME_TAIL;
        for window in [360.0, 390.0, 430.0] {
            let row = window - 32.0;
            assert_eq!(lines(&chips, row), 2, "chips in a {window}px window");
            assert!(
                name <= row,
                "the name and its buttons in a {window}px window"
            );
        }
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

    #[test]
    fn a_known_deck_s_head_ghosts_its_own_words() {
        let html = render(|| {
            rsx! {
                DeckHeadGhost {
                    phone: true,
                    known: crate::known_decks::tests::deck(uuid::Uuid::nil()),
                }
            }
        });
        for class in [
            "stat-chip stat-chip-zone ghost-box",
            "stat-chip stat-chip-money ghost-box",
        ] {
            assert_eq!(html.matches(class).count(), 1, "{class}: {html}");
        }
        // The count and its warning are both off the format's size.
        let warnings = html.matches("stat-chip-warning ghost-box").count();
        assert_eq!(warnings, 2, "{html}");
        let strip = html
            .find("featured-name deck-featured-name")
            .and_then(|at| html.get(at..))
            .unwrap_or_default();
        let words = ["Sai,", "Master", "Thopterist"].map(|word| {
            strip
                .find(&format!("width: {}ch", word.len()))
                .unwrap_or_else(|| panic!("{word}: {strip}"))
        });
        assert!(words.is_sorted(), "the commander's name, word by word");
        assert!(!html.contains("Sai"), "shapes only, no text: {html}");
    }

    #[test]
    fn a_name_s_bars_are_as_wide_as_its_spaced_letters() {
        let html = render(|| rsx! { GhostPhrase { text: "Night Creatures!" } });
        for chars in [5, 10] {
            let width = format!("width: calc({chars} * (1ch + var(--ghost-tracking, 0em)))");
            assert_eq!(html.matches(&width).count(), 1, "{width}: {html}");
        }
        let sheet = include_str!("../assets/magic.css");
        let title = sheet
            .split_once("\n.deck-head-title {")
            .and_then(|(_, rest)| rest.split_once('}'))
            .map_or("", |(rule, _)| rule);
        for spacing in ["letter-spacing: 0.02em;", "--ghost-tracking: 0.02em;"] {
            assert!(title.contains(spacing), "{spacing} in {title}");
        }
    }

    #[test]
    fn known_facts_are_the_loaded_head_s_chips_in_their_order() {
        let deck = crate::known_decks::tests::deck(uuid::Uuid::nil());
        let texts: Vec<String> = known_facts(&deck.profile)
            .into_iter()
            .map(|(_, text)| text)
            .collect();
        assert_eq!(
            texts,
            [
                "41/100 cards",
                "Commander",
                "Sai, Master Thopterist // Sai",
                "$12.50",
                "1 warning"
            ]
        );
    }
}
