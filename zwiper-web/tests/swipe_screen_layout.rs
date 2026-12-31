//! Every swipe screen on the web takes deck Add's layout: one top row, the card under it at one
//! size and place, the docks in one bottom row (QW282). They hold it by drawing through the shared
//! `SwipeScreenBody` and `SwipeBottomRow`, and the sheets keep the card's top one token, so no
//! screen can size or place its card on its own.

/// Every web source that draws a swipe stack.
const SWIPE_SCREENS: [(&str, &str); 6] = [
    (
        "Add",
        include_str!("../src/lib/inbound/screens/deck/cards/add.rs"),
    ),
    (
        "Remove",
        include_str!("../src/lib/inbound/screens/deck/cards/remove.rs"),
    ),
    (
        "Cuts",
        include_str!("../src/lib/inbound/screens/deck/cards/cuts.rs"),
    ),
    (
        "Adds",
        include_str!("../src/lib/inbound/screens/deck/cards/adds.rs"),
    ),
    (
        "set and search swipe",
        include_str!("../src/lib/inbound/cards/browse_swipe.rs"),
    ),
    (
        "commander swipes",
        include_str!("../src/lib/inbound/cards/swipe_select.rs"),
    ),
];

/// The web's own sheet and the components sheets the web serves, where a card's top could be set.
const SHEETS: [(&str, &str); 4] = [
    ("web.css", include_str!("../assets/web.css")),
    (
        "deck_page.css",
        include_str!("../../components/assets/deck_page.css"),
    ),
    (
        "screens/components.css",
        include_str!("../../components/assets/screens/components.css"),
    ),
    (
        "screens/base.css",
        include_str!("../../components/assets/screens/base.css"),
    ),
];

/// zwipe.net's set swipe: its own shell, so it cannot draw through `SwipeScreenBody`, but it keeps
/// the same top row, and no card top, bottom row box or stack height of its own.
const ZITE_SWIPE: &str = include_str!("../../zite/src/components/browse_swipe.rs");
const ZITE_SHEET: &str = include_str!("../../zite/assets/style.css");

/// Every `.rs` file under `dir`, with its path.
fn sources(dir: &std::path::Path) -> std::io::Result<Vec<(std::path::PathBuf, String)>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            out.extend(sources(&path)?);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path)?;
            out.push((path, text));
        }
    }
    Ok(out)
}

#[test]
fn every_swipe_screen_draws_through_the_shared_layout() {
    for (name, source) in SWIPE_SCREENS {
        assert!(
            source.contains("SwipeScreenBody {"),
            "{name} draws its body through SwipeScreenBody"
        );
        assert!(
            source.contains("SwipeBottomRow {"),
            "{name} draws its docks through SwipeBottomRow"
        );
    }
}

/// Each source under `src` that draws a swipe stack outside the screens listed, or builds a
/// swipe body by hand outside the shared layout, with why.
fn strays() -> std::io::Result<Vec<String>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for (path, text) in sources(&root)? {
        let shown = path.display();
        if text.contains("SwipeStack {") && !SWIPE_SCREENS.iter().any(|(_, s)| *s == text) {
            found.push(format!(
                "{shown} draws a swipe stack: add it to SWIPE_SCREENS and draw it through SwipeScreenBody"
            ));
        }
        if !path.ends_with("cards/swipe_screen.rs") && text.contains("\"screen-content card-swipe")
        {
            found.push(format!(
                "{shown} builds a swipe body by hand; use SwipeScreenBody"
            ));
        }
    }
    Ok(found)
}

#[test]
fn no_other_source_draws_a_swipe_stack_or_a_swipe_body_of_its_own() {
    let found = strays();
    assert!(matches!(found.as_deref(), Ok([])), "{found:?}");
}

#[test]
fn no_sheet_moves_a_swipe_screen_s_card_on_its_own() {
    for (name, css) in SHEETS {
        assert!(
            !css.contains("--swipe-card-top:"),
            "{name} sets a swipe screen's card top of its own; every swipe screen's card starts at the shared default"
        );
    }
}

#[test]
fn zwipe_net_s_set_swipe_holds_the_web_app_s_card_box() {
    assert!(
        ZITE_SWIPE.contains("LastRow {"),
        "zite's set swipe draws the shared top row, so its card starts where Add's does"
    );
    assert!(
        !ZITE_SHEET.contains("--swipe-card-top:"),
        "zite's sheet sets a swipe card top of its own; its card starts at the shared default"
    );
    assert!(
        !ZITE_SHEET.contains(".zite-swipe .swipe-bottom-row {\n    position"),
        "zite's sheet places its swipe bottom row itself; it takes the shared bottom row's box"
    );
}

/// Each `name {` block of `source`, to its closing brace.
fn blocks<'a>(source: &'a str, name: &str) -> Vec<&'a str> {
    let opening = format!(" {name} {{");
    source
        .split(opening.as_str())
        .skip(1)
        .map(|rest| {
            let mut depth = 1_usize;
            rest.split_inclusive(['{', '}'])
                .take_while(|part| {
                    let inside = depth > 0;
                    if part.ends_with('{') {
                        depth = depth.saturating_add(1);
                    } else {
                        depth = depth.saturating_sub(1);
                    }
                    inside
                })
                .map(str::len)
                .sum::<usize>()
        })
        .zip(source.split(opening.as_str()).skip(1))
        .filter_map(|(len, rest)| rest.get(..len))
        .collect()
}

#[test]
fn a_card_turned_on_a_swipe_screen_is_turned_in_its_details_too() {
    for (name, source) in SWIPE_SCREENS.into_iter().chain([("zwipe.net", ZITE_SWIPE)]) {
        let stacks = blocks(source, "SwipeStack");
        assert!(!stacks.is_empty(), "{name} draws a swipe stack");
        for stack in stacks {
            assert!(
                stack.contains(" faces,") || stack.contains(" faces:"),
                "{name}'s stack shares the face each card shows: {stack}"
            );
        }
        let drawers = blocks(source, "CardDetailsSheet");
        assert!(!drawers.is_empty(), "{name} opens a details drawer");
        for drawer in drawers {
            assert!(
                (drawer.contains(" face,") || drawer.contains(" face:"))
                    && drawer.contains(" on_face_change"),
                "{name}'s details drawer shows the face its card shows, and turns it: {drawer}"
            );
        }
    }
}

/// The swipe surfaces outside [`SWIPE_SCREENS`] that open a card's details: the shared tag
/// examples, zwipe.net's demo, and the app's own browse pile and tag examples.
const OTHER_SWIPES: [(&str, &str); 4] = [
    (
        "the shared tag examples",
        include_str!("../../components/src/oracle_tag_examples.rs"),
    ),
    (
        "zwipe.net's demo",
        include_str!("../../zite/src/components/home_demo.rs"),
    ),
    (
        "the app's browse pile",
        include_str!("../../zwiper/src/lib/inbound/components/browse_swipe.rs"),
    ),
    (
        "the app's tag examples",
        include_str!("../../zwiper/src/lib/inbound/screens/oracle_tag_examples.rs"),
    ),
];

#[test]
fn a_card_turned_in_a_browse_or_the_demo_is_turned_in_its_details_too() {
    for (name, source) in OTHER_SWIPES {
        for part in ["SwipeStack", "CardDetailsSheet"] {
            let drawn = blocks(source, part);
            assert!(!drawn.is_empty(), "{name} draws a {part}");
            for block in drawn {
                assert!(
                    block.contains(" faces,")
                        || block.contains(" faces: Some(faces)")
                        || (block.contains(" face:") && block.contains(" on_face_change")),
                    "{name}'s {part} shares the face each card shows: {block}"
                );
            }
        }
    }
}
