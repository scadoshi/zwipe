//! A card image keeps the card's box while its bytes download: a ghost at the image's own size
//! holds the box in the ghost fill, the image lies over it unseen, and once the image arrives
//! the ghost lies under it. Without it the box is the image's width and no height until the
//! load event, an empty column where the card will be.

#![expect(
    clippy::string_slice,
    clippy::arithmetic_side_effects,
    reason = "a test: slices CSS around a found rule, offset from where it starts"
)]

const MAGIC: &str = include_str!("../assets/magic.css");
const DRAWER_SWAP: &str = include_str!("../src/drawer_swap.rs");
const GOLDEN: &str = include_str!("html/flip_single.html");

/// The body of the last top-level rule whose selector list ends with `selector`.
fn rule(selector: &str) -> &'static str {
    let open = format!("\n{selector} {{");
    let start = MAGIC.rfind(&open).map_or(0, |at| at + open.len());
    let end = MAGIC[start..]
        .find('}')
        .map_or(MAGIC.len(), |at| start + at);
    &MAGIC[start..end]
}

#[test]
fn a_loading_image_draws_its_ghost_ahead_of_it_at_the_image_s_size() {
    assert!(
        GOLDEN.contains(r#"<div class="flip-face"><img class="card-image-ghost" src="data:image/svg+xml,%3Csvg xmlns=&#39;http://www.w3.org/2000/svg&#39; width=&#39;672&#39; height=&#39;936&#39;/%3E" alt="" draggable=false aria-hidden="true"/><img src="#),
        "{GOLDEN}"
    );
    assert!(GOLDEN.contains(r#"class="img-pending""#), "{GOLDEN}");
}

#[test]
fn the_ghost_is_seen_in_the_ghost_fill_and_pulses() {
    let ghost = rule(".flippable-card-wrapper img.card-image-ghost");
    assert!(ghost.contains("opacity: 1;"), "{ghost}");
    assert!(
        ghost.contains("background-color: var(--border-muted);"),
        "{ghost}"
    );
    assert!(ghost.contains("animation: skeleton-pulse"), "{ghost}");
}

#[test]
fn the_pending_image_and_the_covered_ghost_lie_in_the_other_s_box() {
    let laid = rule(
        ".flippable-card-wrapper > div.flip-face > img.card-image-ghost + img.img-pending,\n.flippable-card-wrapper > div.flip-face > img.card-image-ghost.covered",
    );
    for line in [
        "position: absolute;",
        "inset: 0;",
        "width: 100%;",
        "height: 100%;",
        "max-width: none;",
        "max-height: none;",
    ] {
        assert!(laid.contains(line), "{line}: {laid}");
    }
    let covered = rule(".flippable-card-wrapper > div.flip-face > img.card-image-ghost.covered");
    assert!(covered.contains("animation: none;"), "{covered}");
    let over =
        rule(".flippable-card-wrapper > div.flip-face > img.card-image-ghost + img.img-loaded");
    assert!(
        over.contains("position: relative;"),
        "paints over the ghost: {over}"
    );
}

#[test]
fn the_ghost_holds_still_under_reduced_motion() {
    assert!(
        MAGIC.contains(
            "@media (prefers-reduced-motion: reduce) {\n    .flippable-card-wrapper img.card-image-ghost {\n        animation: none;\n    }\n}"
        ),
        "no pulse"
    );
}

#[test]
fn a_flip_s_crossfade_copies_the_image_and_not_its_ghost() {
    assert!(
        DRAWER_SWAP.contains(":scope > img:not(.card-proxy-sizer):not(.card-image-ghost)"),
        "the ghost is no image part"
    );
}
