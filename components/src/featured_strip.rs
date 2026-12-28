//! The featured strip at the top of a deck's Cards on a phone: the command zone and the main
//! board's MVPs as card images on one line, each labeled, the deck's identity at a glance. The
//! app draws it, and the web does at phone width, so both are the same strip.
//!
//! Every card takes the same width, two and a quarter to the strip's width up to 14rem, whatever
//! the count, so the strip's height never changes when a card joins or leaves; a third and later
//! card peeks in at the faded edge, and a drag (a mouse's too), a sideways wheel or a shifted one
//! brings it in. The strip holds that height from its first frame, each image box
//! ghosted until its art fades in, so nothing under it moves while the deck and its images land.

use std::collections::HashMap;

use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ImageSize;

use crate::card_face_buttons::use_label_flip;
use crate::flippable_card_image::{FlipControls, FlippableCardImage};
use crate::screen_return::ScreenReturns;

/// The deal's keyframes, as the stylesheet names them (`.deck-featured.dealing`).
const DEAL_ANIMATION: &str = "deck-featured-deal";

/// One labeled featured card: its image (when it has one) over its name and role chips.
/// Tapping it fires `on_tap` with the card, and the tap stops at the card so the screen's tap-off
/// doesn't see it. Nothing covers a featured card, so it never floats: the first tap acts. It
/// carries the card's `data-row` and is a stop of the keyboard cursor, Enter acting as a tap.
#[component]
fn StripCard(
    card: Card,
    role: String,
    on_tap: EventHandler<Card>,
    #[props(default)] faces: Option<Signal<HashMap<Uuid, usize>>>,
) -> Element {
    let name = card.scryfall_data.name.clone();
    let sd = card.scryfall_data.clone();
    let has_image = sd.primary_image_url(ImageSize::Normal).is_some();
    let id = sd.id;
    let keyed = card.clone();
    // Flip and Meld follow the role chip under the name, as on the deck page's featured cards.
    let flip = use_label_flip(&sd, faces);
    // The name follows the image: the face turned to, or the melded card.
    let shown_name = flip.shown_name(&sd);
    rsx! {
        div {
            class: "deck-featured-card",
            // Named for the settle, so the strip's cards slide when a star adds or takes one.
            "data-settle-key": "featured-{card.scryfall_data.id}",
            "data-row": "{id}",
            // Opens the card's details: they crossfade from an open card's.
            "data-swap": "card",
            tabindex: "0",
            role: "button",
            "aria-label": "{name}",
            onkeydown: move |event: KeyboardEvent| {
                if event.key() == Key::Enter {
                    event.prevent_default();
                    on_tap.call(keyed.clone());
                }
            },
            onclick: move |event: MouseEvent| {
                event.stop_propagation();
                on_tap.call(card.clone());
            },
            if has_image {
                FlippableCardImage {
                    sd,
                    size: ImageSize::Normal,
                    class: "deck-featured-image".to_string(),
                    draggable: false,
                    face: Some(flip.face()),
                    on_face_change: flip.on_face_change(),
                    controls: FlipControls::Host,
                }
            }
            div { class: "deck-featured-chips",
                span { class: "stat-chip featured-name deck-featured-name", "{shown_name}" }
                div { class: "featured-label deck-featured-label",
                    if !role.is_empty() {
                        span {
                            class: if role == "MVP" { "stat-chip deck-featured-role-mvp" } else { "stat-chip deck-featured-role-zone" },
                            "{role}"
                        }
                    }
                    if has_image {
                        {flip.buttons()}
                    }
                }
            }
        }
    }
}

/// The strip. While the deck loads it is a ghost at the strip's height when `ghost` says the deck
/// likely features a card, else nothing; once loaded, nothing when there is nothing to feature.
///
/// Its cards deal into the held space (opacity and transform only) when it mounts with them, each
/// time `deal_key` changes, and each time its screen comes back from under another
/// ([`ScreenReturns`]); the deal ends on its last card's `animationend`, after which a card
/// starred later just joins.
#[component]
pub fn FeaturedStrip(
    /// `(card, role label)` pairs, command zone first then MVPs.
    cards: Vec<(Card, String)>,
    /// Whether the deck's cards and command zone have all arrived.
    loaded: bool,
    /// Whether to hold the strip's place with a ghost while the deck loads.
    #[props(default)]
    ghost: bool,
    /// The names under the ghost's cards, first to last, where the deck's own are known.
    #[props(default)]
    ghost_names: Vec<String>,
    /// A host's count of entries: each change deals the cards again.
    #[props(default)]
    deal_key: u32,
    /// Fired with the tapped card: the host opens its details or its image.
    on_tap: EventHandler<Card>,
    /// Every card's shown face where the screen keeps them, so a strip card's flip turns its
    /// details and rows too, and theirs turn it.
    #[props(default)]
    faces: Option<Signal<HashMap<Uuid, usize>>>,
) -> Element {
    let dynamic = crate::dynamic_focus::use_dynamic_focus();
    let row_id = use_hook(|| format!("deck-featured-{}", Uuid::new_v4()));
    let bound = row_id.clone();
    let shown = loaded && !cards.is_empty();
    // A mouse drags the row in either style: the Dynamic motion, or Classic's drag-to-scroll.
    use_effect(use_reactive!(|dynamic, shown| {
        if shown {
            if dynamic {
                crate::dynamic_focus::bind_strip(&bound);
            } else {
                crate::dynamic_focus::bind_drag_scroll(&bound);
            }
        }
    }));
    let mut dealing = use_signal(|| true);
    let mut landed = use_signal(|| 0usize);
    let returns = try_use_context::<ScreenReturns>().map_or(0, |ScreenReturns(r)| r());
    use_effect(use_reactive!(|deal_key, returns| {
        let _ = (deal_key, returns);
        landed.set(0);
        dealing.set(true);
    }));
    if !loaded {
        return if ghost {
            rsx! { FeaturedGhost { names: ghost_names } }
        } else {
            rsx! {}
        };
    }
    if cards.is_empty() {
        return rsx! {};
    }
    let count = cards.len();
    rsx! {
        section {
            class: if dealing() { "deck-featured dealing" } else { "deck-featured" },
            onanimationend: move |event: AnimationEvent| {
                if event.animation_name() == DEAL_ANIMATION {
                    let now = landed.peek().saturating_add(1);
                    landed.set(now);
                    if now >= count {
                        dealing.set(false);
                    }
                }
            },
            div {
                id: "{row_id}",
                class: if dynamic { "deck-featured-row scroll-fade-x dynamic-focus" } else { "deck-featured-row scroll-fade-x drag-scroll" },
                "data-settle-scope": "",
                for (card, role) in cards {
                    StripCard { key: "{card.scryfall_data.id}", card, role, on_tap, faces }
                }
            }
        }
    }
}

/// The strip's ghost: three cards' image boxes with their name and role chips, from the row's
/// left, the commander's role tint first and the MVP's after, as most decks feature a commander
/// and MVPs. The first cards take `names`.
#[component]
fn FeaturedGhost(names: Vec<String>) -> Element {
    rsx! {
        section { class: "deck-featured", "aria-hidden": "true",
            div { class: "deck-featured-row scroll-fade-x",
                for (i, (name, role, role_class)) in FEATURED_GHOST_CARDS.into_iter().enumerate() {
                    div { key: "{i}", class: "deck-featured-card",
                        div { class: "deck-featured-image" }
                        // The loaded chips' own boxes in their colors, the name over its role.
                        div { class: "deck-featured-chips",
                            if let Some(text) = names.get(i) {
                                span { class: "stat-chip featured-name deck-featured-name ghost-box", crate::GhostPhrase { text: text.clone() } }
                            } else {
                                span { class: "stat-chip featured-name deck-featured-name ghost-box", style: "width: {name};", "\u{a0}" }
                            }
                            div { class: "featured-label deck-featured-label",
                                span { class: "stat-chip {role_class} ghost-box", style: "width: {role};", "\u{a0}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The ghost strip's cards: each name chip's width, its role chip's width and the role's tint.
const FEATURED_GHOST_CARDS: [(&str, &str, &str); 3] = [
    ("7rem", "4.5rem", "deck-featured-role-zone"),
    ("6rem", "2.75rem", "deck-featured-role-mvp"),
    ("6.5rem", "2.75rem", "deck-featured-role-mvp"),
];

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// A transform card with an image per face, as Delver of Secrets is served.
    fn two_faced() -> Card {
        let json = include_str!("../../zwipe-ui/src/test_support/card.json");
        let mut card: serde_json::Value =
            serde_json::from_str(json).expect("the fixture card parses");
        let sd = card.get_mut("scryfall_data").expect("its data");
        let front = sd["image_uris"].clone();
        sd["image_uris"] = serde_json::Value::Null;
        sd["oracle_text"] = serde_json::Value::Null;
        sd["card_faces"] = serde_json::json!([
            { "object": "card_face", "name": "Delver of Secrets", "mana_cost": "{U}",
              "type_line": "Creature — Human Wizard", "oracle_text": "Upkeep.", "image_uris": front },
            { "object": "card_face", "name": "Insectile Aberration", "mana_cost": "",
              "type_line": "Creature — Human Insect", "oracle_text": "Flying", "image_uris": front }
        ]);
        serde_json::from_value(card).expect("the two-faced card parses")
    }

    #[test]
    fn a_strip_card_shows_the_face_its_screen_shares() {
        fn app() -> Element {
            let card = two_faced();
            let faces = use_signal(|| HashMap::from([(card.scryfall_data.id, 1_usize)]));
            rsx! {
                StripCard { card, role: "MVP".to_owned(), on_tap: |_: Card| {}, faces }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        let html = dioxus_ssr::render(&dom);
        assert!(html.contains(r#"alt="Insectile Aberration""#), "{html}");
    }

    /// On a phone, the name has its line to itself, and Flip follows the role chip under it,
    /// never over the image or the name.
    #[test]
    fn a_double_faced_strip_card_puts_flip_after_its_role_under_the_name() {
        fn app() -> Element {
            rsx! {
                StripCard { card: two_faced(), role: "MVP".to_owned(), on_tap: |_: Card| {} }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let (above, line) = html
            .split_once(r#"class="featured-label deck-featured-label""#)
            .expect("the line under the name");
        assert!(
            !above.contains(r#"data-action="flip""#),
            "nothing over the image or the name: {above}"
        );
        assert!(
            above.contains("deck-featured-name"),
            "the name above: {above}"
        );
        let role = line.find("deck-featured-role").expect("the role chip");
        let flip = line
            .find(r#"data-action="flip""#)
            .expect("Flip on the line");
        assert!(role < flip, "the role, then Flip: {line}");
    }

    #[test]
    fn a_strip_card_is_a_stop_the_keyboard_cursor_can_focus() {
        fn app() -> Element {
            let json = include_str!("../../zwipe-ui/src/test_support/card.json");
            let card: Card = serde_json::from_str(json).expect("the fixture card parses");
            rsx! {
                StripCard { card, role: "MVP".to_owned(), on_tap: |_: Card| {} }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let (_, tag) = html
            .split_once(r#"class="deck-featured-card""#)
            .expect("the strip card");
        let (tag, _) = tag.split_once('>').expect("its tag");
        assert!(tag.contains("data-row="), "{tag}");
        assert!(tag.contains(r#"tabindex="0""#), "{tag}");
        assert!(tag.contains(r#"role="button""#), "{tag}");
    }

    /// Until the browser answers on motion the strip is Classic, its row carrying the class a
    /// mouse's drag-to-scroll reads, the same row id the drag binds to.
    #[test]
    fn a_classic_strip_s_row_takes_the_mouse_drag() {
        fn app() -> Element {
            let json = include_str!("../../zwipe-ui/src/test_support/card.json");
            let card: Card = serde_json::from_str(json).expect("the fixture card parses");
            rsx! {
                FeaturedStrip { cards: vec![(card, "MVP".to_owned())], loaded: true, on_tap: |_: Card| {} }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let (_, row) = html
            .split_once(r#"id="deck-featured-"#)
            .expect("the strip's row");
        let (row, _) = row.split_once('>').expect("its tag");
        assert!(
            row.contains(r#"class="deck-featured-row scroll-fade-x drag-scroll""#),
            "{row}"
        );
    }

    #[test]
    fn a_strip_card_marks_itself_as_opening_another_card() {
        fn app() -> Element {
            let json = include_str!("../../zwipe-ui/src/test_support/card.json");
            let card: Card = serde_json::from_str(json).expect("the fixture card parses");
            rsx! {
                StripCard { card, role: "MVP".to_owned(), on_tap: |_: Card| {} }
            }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let (_, tag) = html
            .split_once(r#"class="deck-featured-card""#)
            .expect("the strip card");
        let (tag, _) = tag.split_once('>').expect("its tag");
        assert!(
            tag.contains(r#"data-swap="card""#),
            "the details crossfade on its click: {tag}"
        );
    }
}
