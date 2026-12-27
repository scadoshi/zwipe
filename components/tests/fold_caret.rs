//! A fold's caret: the back chevron as an SVG, turned by the fold's own state, down while the
//! fold is shut and up while it is open, easing between the two.

#![expect(clippy::panic, reason = "test helpers: a missing rule fails the test")]

use components::{FoldCaret, GroupFold, MAGIC_CSS};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;

fn render(app: fn() -> Element) -> String {
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dioxus_ssr::render(&dom)
}

/// The body of the stylesheet rule that opens with `selector`.
fn rule(selector: &str) -> &'static str {
    let (_, rest) = MAGIC_CSS
        .split_once(&format!("\n{selector} {{"))
        .unwrap_or_else(|| panic!("no rule {selector}"));
    rest.split_once('}').map_or(rest, |(body, _)| body)
}

#[test]
fn the_caret_is_the_back_chevron_hidden_from_readers() {
    let html = render(|| rsx! { FoldCaret {} });
    assert!(html.starts_with(r#"<svg class="card-row-arrow""#), "{html}");
    assert!(html.contains(r#"aria-hidden="true""#), "{html}");
    assert!(
        html.contains(r#"<path d="M15 5 8 12l7 7"></path>"#),
        "{html}"
    );
    let ghost = render(|| rsx! { FoldCaret { class: "ghost-box" } });
    assert!(
        ghost.starts_with(r#"<svg class="card-row-arrow ghost-box""#),
        "{ghost}"
    );
}

#[test]
fn an_open_fold_and_a_shut_one_carry_the_state_the_caret_turns_on() {
    let open = render(
        || rsx! { GroupFold { title: "Creatures", open: true, on_toggle: |()| {}, "rows" } },
    );
    assert!(open.starts_with(r#"<div class="deck-fold""#), "{open}");
    assert!(open.contains(r#"aria-expanded="true""#), "{open}");
    let shut = render(
        || rsx! { GroupFold { title: "Creatures", open: false, on_toggle: |()| {}, "rows" } },
    );
    assert!(
        shut.starts_with(r#"<div class="deck-fold folded""#),
        "{shut}"
    );
    assert!(shut.contains(r#"aria-expanded="false""#), "{shut}");
    for html in [&open, &shut] {
        let (head, _) = html.split_once("deck-fold-body").unwrap_or_default();
        assert!(
            head.contains(r#"class="card-row-arrow""#),
            "the caret sits in the head: {head}"
        );
    }
}

#[test]
fn the_caret_points_up_while_open_and_down_while_shut_and_eases_between() {
    assert!(
        rule(".deck-fold-head .card-row-arrow").contains("transform: rotate(90deg);"),
        "open points up"
    );
    assert!(
        rule(".deck-fold.folded .deck-fold-head .card-row-arrow")
            .contains("transform: rotate(270deg);"),
        "shut points down"
    );
    let base = rule(".card-row-arrow");
    assert!(base.contains("transition: transform 0.2s ease;"), "{base}");
    assert!(base.contains("stroke-linecap: round;"), "{base}");
}

/// One chunky caret for every fold: a heavy round stroke at a size that reads beside a heading.
#[test]
fn the_caret_is_the_thick_round_chevron() {
    let base = rule(".card-row-arrow");
    for want in [
        "stroke-width: 3;",
        "stroke-linecap: round;",
        "stroke-linejoin: round;",
        "width: 1.375rem;",
        "height: 1.375rem;",
    ] {
        assert!(base.contains(want), "{want} in {base}");
    }
}

/// The chip folds (the deck list's Tags, the reasons on suggested commanders) draw the same
/// caret, not a text triangle.
#[test]
fn chip_folds_draw_the_fold_caret() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for file in [
        "components/src/deck_list_controls.rs",
        "components/src/suggestion_reasons.rs",
    ] {
        let source = std::fs::read_to_string(root.join(file)).unwrap_or_default();
        assert!(source.contains("FoldCaret"), "{file} draws FoldCaret");
        assert!(
            !source.contains("\\u{25B8}") && !source.contains("\\u{25b8}"),
            "{file} has no triangle"
        );
    }
}

/// A fold chip centers its caret on the label's line instead of sitting it on the baseline.
#[test]
fn a_fold_chip_centers_its_caret_on_the_label() {
    let css = components::SCREENS_CSS;
    let at = css
        .find(".chip:has(> .chip-fold-arrow) {")
        .unwrap_or_else(|| panic!("no fold chip rule"));
    let body = css[at..].split_once('}').map_or("", |(b, _)| b);
    assert!(body.contains("align-items: center;"), "{body}");
}

/// A stats fold's head folds from anywhere across it, so its heading fills it and any of it
/// lights the heading. A ghost, which has no button, stays unlit.
#[test]
fn a_stats_folds_heading_lights_across_its_whole_width() {
    assert!(
        rule(".deck-fold-head:not(.group-head) > .group-heading").contains("flex: 1 1 auto;"),
        "the heading fills the head"
    );
    let lit = "\n    .deck-fold-head:not(.group-head):hover > .group-heading > .deck-fold-toggle[role=\"button\"] {\n        background-color: ";
    assert!(MAGIC_CSS.contains(lit), "the whole head lights it");
}
