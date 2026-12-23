//! Every surface that draws a full card is rounded at the printed card's own corner: its radius is
//! `--card-corner`, and the one rule under "The printed card's corner" in `magic.css` keeps the
//! app's squircle off it, which would leave the scan's white corners showing.

#![expect(
    clippy::string_slice,
    clippy::arithmetic_side_effects,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test: it cuts the sheets at offsets it has just found in them, and a sheet it cannot read fails it"
)]

use std::fs;
use std::path::{Path, PathBuf};

/// Every sheet that styles a card: the shared ones, the web client's and zwipe.net's.
const SHEETS: [&str; 11] = [
    "assets/magic.css",
    "assets/card_lift.css",
    "assets/filter.css",
    "assets/deck_page.css",
    "assets/guides.css",
    "assets/screens/base.css",
    "assets/screens/components.css",
    "assets/screens/screens-a.css",
    "assets/screens/screens-b.css",
    "../zwiper-web/assets/web.css",
    "../zite/assets/style.css",
];

/// The aspect ratios a box in the card's shape is given.
const CARD_RATIOS: [&str; 3] = ["63 / 88", "488 / 680", "5 / 7"];

/// Boxes in the card's ratio that draw nothing of their own: the lift's place, and the room a
/// dragged hand card leaves.
const BARE_BOXES: [&str; 2] = ["card-lift-place", "home-hand-card"];

/// Classes that are a full card, or the box right around one: a radius set on one is the card's.
const CARD_CLASSES: [&str; 11] = [
    "card-image",
    "carousel-card-image",
    "skeleton-image",
    "deck-head-card-image",
    "deck-head-card-ghost",
    "deck-featured-image",
    "home-hand-face",
    "card-stack-card",
    "card-lift-face",
    "cover-flow-ghost",
    "hover-stack-card",
];

/// The files that draw card images. A new one joins once its surface wears the card's corner.
const DRAWS_CARDS: [&str; 15] = [
    "components/src/card_lift.rs",
    "components/src/card_row.rs",
    "components/src/card_stack.rs",
    "components/src/cover_flow.rs",
    "components/src/deck_drawer.rs",
    "components/src/deck_page.rs",
    "components/src/featured_strip.rs",
    "components/src/flippable_card_image.rs",
    "components/src/home_hand.rs",
    "components/src/printing_sheet.rs",
    "components/src/swipe_stack.rs",
    "zwiper/src/lib/inbound/components/interactions/swipe/stack.rs",
    "zwiper/src/lib/inbound/screens/card/mod.rs",
    "zwiper/src/lib/inbound/screens/deck/card/components/printing_sheet.rs",
    "zwiper-web/src/lib/inbound/screens/card/mod.rs",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// `css` without its comments.
fn uncommented(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(open) = rest.find("/*") {
        out.push_str(&rest[..open]);
        rest = rest[open..]
            .find("*/")
            .map_or("", |close| &rest[open + close + 2..]);
    }
    out.push_str(rest);
    out
}

/// Every innermost rule of every sheet as (sheet, selector list, declarations).
fn rules() -> Vec<(&'static str, String, String)> {
    let mut rules = Vec::new();
    for sheet in SHEETS {
        let css = uncommented(&fs::read_to_string(root().join(sheet)).unwrap());
        for chunk in css.split('}') {
            let Some((head, body)) = chunk.rsplit_once('{') else {
                continue;
            };
            let selector = head.rsplit(['{', ';']).next().unwrap_or(head);
            let selector = selector.split_whitespace().collect::<Vec<_>>().join(" ");
            rules.push((sheet, selector, body.to_owned()));
        }
    }
    rules
}

/// The value `body` gives `property`.
fn value<'css>(body: &'css str, property: &str) -> Option<&'css str> {
    body.split(';').find_map(|declaration| {
        let (name, value) = declaration.split_once(':')?;
        (name.trim() == property).then(|| value.trim())
    })
}

/// The selector list of the rule that rounds every card surface.
fn round_list() -> String {
    rules()
        .into_iter()
        .find(|(_, selector, body)| {
            selector.contains(".card-lift-face") && value(body, "corner-shape") == Some("round")
        })
        .map(|(_, selector, _)| selector)
        .expect("magic.css rounds the card surfaces in one rule")
}

/// The class names in `selector`.
fn classes(selector: &str) -> Vec<&str> {
    selector
        .split('.')
        .skip(1)
        .filter_map(|after| {
            after
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
                .next()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

#[test]
fn no_sheet_spells_the_card_corner_out() {
    let spelled: Vec<String> = rules()
        .into_iter()
        .filter(|(_, _, body)| {
            ["border-radius", "clip-path"].iter().any(|property| {
                value(body, property).is_some_and(|value| {
                    ["4.75%", "3.4%", "3.5%", "3.6%", "5%"]
                        .iter()
                        .any(|literal| value.split([' ', '(', ')']).any(|word| word == *literal))
                })
            })
        })
        .map(|(sheet, selector, _)| format!("{sheet}: {selector}"))
        .collect();
    assert!(spelled.is_empty(), "use var(--card-corner): {spelled:#?}");
}

#[test]
fn a_card_surface_takes_the_card_corner_and_is_rounded() {
    let round = round_list();
    let rounded = classes(&round);
    let mut wrong = Vec::new();
    for (sheet, selector, body) in rules() {
        let Some(radius) = value(&body, "border-radius") else {
            continue;
        };
        for one in selector.split(',') {
            let subject = one.split([' ', '>', '+', '~']).next_back().unwrap_or(one);
            if subject.contains("::") {
                continue;
            }
            let is_card = classes(subject)
                .iter()
                .any(|class| CARD_CLASSES.contains(class));
            let card_corner = radius.contains("var(--card-corner");
            if is_card && !card_corner && radius != "inherit" {
                wrong.push(format!("{sheet}: {one} has radius {radius}"));
            }
            if card_corner && !classes(one).iter().any(|class| rounded.contains(class)) {
                wrong.push(format!("{sheet}: {one} is not in the round rule"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_box_in_the_card_ratio_is_rounded_as_a_card() {
    let round = round_list();
    let rounded = classes(&round);
    let missing: Vec<String> = rules()
        .into_iter()
        .filter(|(_, _, body)| {
            value(body, "aspect-ratio").is_some_and(|ratio| CARD_RATIOS.contains(&ratio))
        })
        .filter(|(_, selector, _)| {
            !classes(selector)
                .iter()
                .any(|class| rounded.contains(class) || BARE_BOXES.contains(class))
        })
        .map(|(sheet, selector, _)| format!("{sheet}: {selector}"))
        .collect();
    assert!(missing.is_empty(), "add to the round rule: {missing:#?}");
}

/// The `.rs` files under `dir` that name a card image size.
fn drawing(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            drawing(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs")
            && fs::read_to_string(&path).unwrap().contains("ImageSize::")
        {
            found.push(path);
        }
    }
}

#[test]
fn a_new_file_that_draws_cards_is_looked_at() {
    let workspace = root().join("..").canonicalize().unwrap();
    let mut found = Vec::new();
    for crate_src in ["components/src", "zwiper/src", "zwiper-web/src", "zite/src"] {
        drawing(&workspace.join(crate_src), &mut found);
    }
    let new: Vec<String> = found
        .iter()
        .filter_map(|path| path.strip_prefix(&workspace).ok())
        .map(|path| path.to_string_lossy().into_owned())
        .filter(|path| !DRAWS_CARDS.contains(&path.as_str()))
        .collect();
    assert!(
        new.is_empty(),
        "give the new surface --card-corner, add it to the round rule in magic.css, then list the file here: {new:#?}"
    );
}
