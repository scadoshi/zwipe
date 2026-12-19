//! One corner for every row's art thumb: each rule that rounds a card row's art (the image, its
//! frame's sheen, its ghost, its proxy, the deck row's crop) takes `--row-art-radius`, and the
//! token is defined once, on `.card-row`, as a share of the row's own corner. Taking the row's
//! corner less the art's inset instead left the art near square wherever the corner is scaled
//! down (the iPhone's).

const SHEETS: [(&str, &str); 2] = [
    ("magic.css", include_str!("../assets/magic.css")),
    (
        "screens/components.css",
        include_str!("../assets/screens/components.css"),
    ),
];

/// Selectors that draw a row's art box.
const ART_SELECTORS: [&str; 6] = [
    ".card-row-art {",
    ".card-row-art-frame > .card-sheen {",
    ".skeleton-bar.card-row-art {",
    ".card-proxy.card-row-art {",
    ".deck-list-row > :is(.deck-row-art-img, .skeleton-deck-list-art) {",
    ".card-row {",
];

fn rule<'a>(css: &'a str, selector: &str) -> Option<&'a str> {
    let start = css.find(&format!("\n{selector}"))?;
    css.get(start..)?.split("\n}").next()
}

#[test]
fn every_row_art_corner_is_the_one_token() {
    let mut seen = 0;
    for (name, css) in SHEETS {
        for selector in ART_SELECTORS {
            let Some(body) = rule(css, selector) else {
                continue;
            };
            seen += 1;
            if selector == ".card-row {" {
                assert!(
                    body.contains("--row-art-radius: calc(var(--panel-radius) *"),
                    "{name}: .card-row defines --row-art-radius from the row's corner"
                );
            } else {
                assert!(
                    body.contains("border-radius: var(--row-art-radius);"),
                    "{name}: {selector} rounds with --row-art-radius"
                );
            }
        }
    }
    assert_eq!(seen, ART_SELECTORS.len(), "every art rule was found");
}

#[test]
fn no_art_corner_subtracts_the_inset() {
    for (name, css) in SHEETS {
        for line in css.lines() {
            assert!(
                !(line.contains("border-radius: max(0.15rem, calc(var(--panel-radius) -")),
                "{name}: an art corner that subtracts the inset leaves it square: {line}"
            );
        }
    }
}
