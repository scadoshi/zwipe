//! Every swipe screen in the app takes deck Add's layout: one top row, then the card filling the
//! rest at one size and place (QW282). They hold it by drawing through the shared
//! `SwipeScreenBody`, so no screen can size or place its card on its own.

/// Every app source that draws a swipe stack on a screen.
const SWIPE_SCREENS: [(&str, &str); 7] = [
    (
        "Add",
        include_str!("../src/lib/inbound/screens/deck/card/add.rs"),
    ),
    (
        "Remove",
        include_str!("../src/lib/inbound/screens/deck/card/remove.rs"),
    ),
    (
        "Cuts",
        include_str!("../src/lib/inbound/screens/deck/card/cuts.rs"),
    ),
    (
        "Adds",
        include_str!("../src/lib/inbound/screens/deck/card/adds.rs"),
    ),
    (
        "set and search swipe",
        include_str!("../src/lib/inbound/components/browse_swipe.rs"),
    ),
    (
        "commander swipes",
        include_str!("../src/lib/inbound/screens/deck/components/swipe_select.rs"),
    ),
    (
        "a tag's examples",
        include_str!("../src/lib/inbound/screens/oracle_tag_examples.rs"),
    ),
];

/// The stack's own source, which defines it rather than drawing a screen with it.
const STACK: &str = include_str!("../src/lib/inbound/components/interactions/swipe/stack.rs");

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
    }
}

/// Each source under `src` that draws a swipe stack outside the screens listed, or builds a
/// swipe body by hand outside the shared layout, with why.
fn strays() -> std::io::Result<Vec<String>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for (path, text) in sources(&root)? {
        let shown = path.display();
        if text.contains("SwipeStack {")
            && text != STACK
            && !SWIPE_SCREENS.iter().any(|(_, s)| *s == text)
        {
            found.push(format!(
                "{shown} draws a swipe stack: add it to SWIPE_SCREENS and draw it through SwipeScreenBody"
            ));
        }
        if !path.ends_with("components/swipe_screen.rs")
            && text.contains("\"screen-content card-swipe")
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
