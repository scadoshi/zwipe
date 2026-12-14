//! A split deck page is the deck's profile alone, for a host that draws the cards in a layer of
//! its own; a wide page puts the cards in a main column beside a side column of the profile's
//! panels, under the head.

use components::DeckPage;
use dioxus::prelude::*;

fn page(split: bool) -> Element {
    rsx! {
        DeckPage {
            head: rsx! { h1 { "Head" } },
            featured: (!split).then(|| rsx! { p { "Featured" } }),
            controls: (!split).then(|| rsx! { p { "Controls" } }),
            bands: (!split).then(|| rsx! { p { "Bands" } }),
            side: (!split).then(|| rsx! { p { "Side" } }),
            profile: split.then(|| rsx! { p { "Profile" } }),
            split,
        }
    }
}

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dioxus_ssr::render(&dom)
}

#[test]
fn a_split_page_is_the_head_over_the_profile_alone() {
    let html = render(|| page(true));
    assert!(
        html.starts_with(r#"<div class="deck-page deck-page-split" data-settle-scope="">"#),
        "{html}"
    );
    let head = html.find("Head").expect("the head");
    let profile = html.find("Profile").expect("the profile");
    assert!(head < profile, "{html}");
    assert!(!html.contains("deck-columns"), "{html}");
}

#[test]
fn a_wide_page_puts_the_cards_beside_the_side_column_under_the_head() {
    let html = render(|| page(false));
    assert!(
        html.starts_with(r#"<div class="deck-page" data-settle-scope="">"#),
        "{html}"
    );
    let (top, columns) = html
        .split_once(r#"<div class="deck-columns">"#)
        .expect("the two columns");
    assert!(top.contains("Head"), "the head runs across the top: {html}");
    let (main, side) = columns
        .split_once(r#"<div class="deck-side">"#)
        .expect("the side column");
    assert!(main.starts_with(r#"<div class="deck-main">"#), "{html}");
    let order: Vec<usize> = ["Featured", "Controls", "Bands"]
        .iter()
        .map(|part| main.find(part).expect("in the main column"))
        .collect();
    assert!(
        order.is_sorted(),
        "featured, controls, then the cards: {main}"
    );
    assert!(side.contains("Side"), "{side}");
}

#[test]
fn the_side_column_stays_in_view_and_never_draws_a_rule_or_a_panel() {
    let css = components::MAGIC_CSS;
    let block = css
        .split("@media (min-width: 75rem)")
        .skip(1)
        .filter_map(|rest| rest.get(..rest.find("\n}\n")?))
        .find(|block| block.contains(".deck-side"))
        .unwrap();
    let side = block
        .split(".deck-side {")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .unwrap();
    assert!(side.contains("position: sticky"), "{side}");
    assert!(side.contains("overflow-y: auto"), "{side}");
    for drawn in ["border:", "border-left", "border-right", "background"] {
        assert!(!side.contains(drawn), "no {drawn}: {side}");
    }
}

#[test]
fn the_side_column_breakpoint_is_the_one_the_page_switches_at() {
    assert_eq!(components::DECK_SIDE_PX, 75 * 16, "75rem");
    let grid = "    .deck-page:has(> .deck-columns) {\n        display: grid;\n        \
                grid-template-columns: minmax(0, 1fr) 25rem;";
    let opens_two_columns = components::MAGIC_CSS
        .split("\n@media ")
        .skip(1)
        .filter(|block| block.contains(grid))
        .all(|block| block.starts_with("(min-width: 75rem) {\n"));
    assert!(
        opens_two_columns && components::MAGIC_CSS.contains(grid),
        "the stylesheet's two columns start where the page stops switching"
    );
}
