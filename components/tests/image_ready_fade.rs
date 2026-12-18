//! A card image that replaces its ghost eases in with one shared fade, `--image-ready-ms` on
//! `--image-ready-ease`, which reduced motion sets to nothing. Every rule that fades such an
//! image in (the flippable card image, the swipe stack's, the hand's, a row's art) takes its
//! opacity transition from those two properties, never a literal of its own, and a row's art
//! waits for its bytes as the card image does.

#![expect(
    clippy::string_slice,
    clippy::arithmetic_side_effects,
    reason = "a test: it walks CSS text by byte offsets it found in that text"
)]

/// Every sheet zwipe writes itself that draws card images, with its name for failure messages.
const SHEETS: [(&str, &str); 4] = [
    ("magic.css", include_str!("../assets/magic.css")),
    (
        "screens-a.css",
        include_str!("../assets/screens/screens-a.css"),
    ),
    (
        "screens-b.css",
        include_str!("../assets/screens/screens-b.css"),
    ),
    ("deck_page.css", include_str!("../assets/deck_page.css")),
];

/// Selector parts that name a card image which replaces its ghost.
const READY_IMAGES: [&str; 3] = [".flippable-card-wrapper", ".home-hand-img", ".card-row-art"];

/// The one opacity transition those images take.
const SHARED: &str = "opacity var(--image-ready-ms) var(--image-ready-ease)";

/// The sheet with its comments taken out.
fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start..]
            .find("*/")
            .map_or("", |end| &rest[start + end + 2..]);
    }
    out.push_str(rest);
    out
}

/// Each innermost rule as (selector, body).
fn leaf_rules(css: &str) -> Vec<(String, String)> {
    let mut rules = Vec::new();
    let mut from = 0;
    while let Some(open) = css[from..].find('{').map(|i| i + from) {
        let Some(close) = css[open..].find('}').map(|i| i + open) else {
            break;
        };
        let body = &css[open + 1..close];
        if body.contains('{') {
            from = open + 1;
            continue;
        }
        let head_start = css[..open].rfind(['}', '{', ';']).map_or(0, |i| i + 1);
        rules.push((css[head_start..open].trim().to_owned(), body.to_owned()));
        from = close + 1;
    }
    rules
}

#[test]
fn the_shared_fade_is_defined_once_and_reduced_motion_stills_it() {
    let magic = strip_comments(SHEETS[0].1);
    let defined = leaf_rules(&magic)
        .into_iter()
        .filter(|(selector, body)| selector == ":root" && body.contains("--image-ready-ms:"))
        .count();
    assert_eq!(
        defined, 2,
        "magic.css sets --image-ready-ms on :root twice: the fade, and 0s under reduced motion"
    );
    assert!(
        magic.contains("--image-ready-ms: 0s;"),
        "reduced motion shows a ready image at once"
    );
    for (name, css) in SHEETS.iter().skip(1) {
        assert!(
            !css.contains("--image-ready-ms:"),
            "{name}: only magic.css defines the shared fade"
        );
    }
}

#[test]
fn every_ready_image_fades_in_on_the_shared_fade() {
    let mut checked = 0;
    for (name, css) in SHEETS {
        for (selector, body) in leaf_rules(&strip_comments(css)) {
            // A sheen over the art is a layer of its own, not the image.
            if !READY_IMAGES.iter().any(|part| selector.contains(part))
                || selector.contains(".card-sheen")
            {
                continue;
            }
            for decl in body.split(';') {
                let Some((prop, value)) = decl.split_once(':') else {
                    continue;
                };
                if prop.trim() != "transition" || !value.contains("opacity") {
                    continue;
                }
                checked += 1;
                assert!(
                    value.contains(SHARED),
                    "{name}: `{selector}` fades its image with `{}`, not the shared {SHARED}",
                    value.trim()
                );
            }
        }
    }
    assert!(
        checked >= 4,
        "found {checked} image fades; the walk lost its rules"
    );
}

#[test]
fn a_row_s_art_waits_for_its_bytes() {
    let row = include_str!("../src/card_row.rs");
    assert!(
        row.contains("\"img-pending\"") && row.contains("mark_image_seen(&url)"),
        "card_row.rs: a row's art is pending until its own load, and marks the crop seen"
    );
    let magic = strip_comments(SHEETS[0].1);
    assert!(
        leaf_rules(&magic).iter().any(|(selector, body)| {
            selector == ".card-row-art.img-pending" && body.contains("opacity: 0")
        }),
        "magic.css: a pending row art is unseen until it eases in"
    );
}

#[test]
fn a_stack_card_s_image_waits_for_its_bytes_and_eases_in() {
    let stack = include_str!("../src/card_stack.rs");
    assert!(
        stack.contains("\"img-pending\"") && stack.contains("mark_image_seen(&src)"),
        "card_stack.rs: a stack card's image is pending until its own load, and marks it seen"
    );
    let rules = leaf_rules(&strip_comments(SHEETS[0].1));
    assert!(
        rules.iter().any(|(selector, body)| {
            selector == ".card-stack-card img.img-pending" && body.contains("opacity: 0")
        }),
        "magic.css: a pending stack card image is unseen until it eases in"
    );
    let fades: Vec<&String> = rules
        .iter()
        .filter(|(selector, body)| {
            selector.contains(".card-stack-card img") && body.contains("transition")
        })
        .map(|(_, body)| body)
        .collect();
    assert!(
        !fades.is_empty() && fades.iter().all(|body| body.contains(SHARED)),
        "magic.css: a stack card image eases in on the shared {SHARED}: {fades:?}"
    );
}
