//! A read-only chip centers its one line in a browser that can't center a block's own lines too.

/// The two sheets the read-only chips are drawn by: the app's and the web app's.
const SHEETS: [(&str, &str); 2] = [
    ("magic.css", include_str!("../assets/magic.css")),
    (
        "05-magic.css",
        include_str!("../../zwiper-web/assets/sheets/05-magic.css"),
    ),
];

/// The read-only chips, each with a padding of its own that the fallback has to come after.
const CHIPS: [&str; 4] = [
    ".detail-chip",
    ".chip-note",
    ".card-row-price",
    ".card-row-stat",
];

#[test]
fn a_browser_that_centers_no_block_pads_a_chip_evenly() {
    for (sheet, css) in SHEETS {
        let (before, rest) = css
            .split_once("@supports not (color: light-dark(red, red)) {")
            .unwrap_or_else(|| panic!("{sheet} lost the chips' fallback"));
        let (selectors, body) = rest.split_once('{').unwrap();
        for chip in CHIPS {
            assert!(selectors.contains(chip), "{sheet}: {chip} in {selectors}");
            assert!(
                before.contains(&format!("\n{chip} {{")),
                "{sheet}: {chip}'s own rule comes first"
            );
        }
        let body = body.split('}').next().unwrap();
        assert!(
            body.contains("padding-block: calc((var(--chip-h) - 2px - 1lh) / 2);"),
            "{sheet}: {body}"
        );
    }
}
