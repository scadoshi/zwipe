//! A stack card's flag and quantity badge sit side by side at its top right, in one holder, so a
//! flagged card with copies shows both cleanly, a starred card's star leading them. The star is
//! the Star button's icon, not a font glyph whose size depends on the fonts present. The Magic
//! sheet's rules for the holder and the badges are in `magic_rules.rs`.

#![expect(clippy::panic, reason = "a test: a missing part fails the test")]

use std::collections::HashSet;

use components::{CardStack, Flagged, StackCard};
use dioxus::prelude::*;
use zwipe_core::domain::card::Card;

/// A real card as the API serves it, shared with zwipe-ui's tests.
fn card() -> Card {
    let json = include_str!("../../zwipe-ui/src/test_support/card.json");
    serde_json::from_str(json).unwrap_or_else(|e| panic!("the fixture card: {e}"))
}

/// A starred, flagged card with two copies, its badges as the stack draws them.
fn badges() -> String {
    fn app() -> Element {
        let card = card();
        let id = card.scryfall_data.id;
        let flagged = use_signal(move || HashSet::from([id]));
        use_context_provider(|| Flagged(flagged.into()));
        rsx! {
            CardStack {
                cards: vec![StackCard { card, qty: 2, face: 0, board: None, starred: true }],
                on_select: |_| {},
            }
        }
    }
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    let html = dioxus_ssr::render(&dom);
    let (_, holder) = html
        .split_once(r#"<div class="card-stack-badges">"#)
        .unwrap_or_else(|| panic!("the badges' holder: {html}"));
    holder.to_owned()
}

#[test]
fn star_flag_and_quantity_share_one_holder_in_that_order() {
    let holder = badges();
    let at = |class: &str| {
        holder
            .find(&format!(r#"class="{class}""#))
            .unwrap_or_else(|| panic!("{class} in the holder: {holder}"))
    };
    let (star, flag, qty) = (
        at("card-stack-star"),
        at("card-stack-flag"),
        at("card-stack-qty"),
    );
    assert!(
        star < flag && flag < qty,
        "star, then flag, then quantity: {holder}"
    );
}

#[test]
fn the_star_badge_draws_the_star_button_s_icon() {
    let holder = badges();
    let (_, star) = holder
        .split_once(r#"class="card-stack-star""#)
        .unwrap_or_else(|| panic!("the star badge: {holder}"));
    let (star, _) = star
        .split_once("</span>")
        .unwrap_or_else(|| panic!("its end: {holder}"));
    assert!(
        star.contains(components::STAR_ON),
        "the Star button's SVG: {star}"
    );
    assert!(!star.contains('\u{2605}'), "no star glyph: {star}");
}
