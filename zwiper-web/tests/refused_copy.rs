//! A copy the browser refuses says so wherever the web app copies: the card page, Share's link and
//! both Exports, whose button then shows no check.

/// Each screen that copies, with how many times it does.
const COPIES: [(&str, &str, usize); 3] = [
    (
        "the card page",
        include_str!("../src/lib/inbound/screens/card/mod.rs"),
        1,
    ),
    (
        "Share",
        include_str!("../src/lib/inbound/screens/deck/view/dialogs.rs"),
        1,
    ),
    (
        "Export",
        include_str!("../src/lib/inbound/screens/deck/export.rs"),
        1,
    ),
];

#[test]
fn every_copy_on_the_web_says_when_it_was_refused() {
    for (screen, source, copies) in COPIES {
        assert_eq!(
            source.matches("browser::copy_to_clipboard(").count(),
            copies,
            "{screen}"
        );
        assert_eq!(source.matches("copy_failed()").count(), copies, "{screen}");
    }
}

#[test]
fn both_exports_take_the_check_off_a_refused_copy() {
    let source = include_str!("../src/lib/inbound/screens/deck/export.rs");
    let drawers = source.matches("        ExportDrawer {").count();
    assert_eq!(drawers, 2, "the owner's and a shared deck's");
    assert_eq!(
        source.matches("            copy_refused: ").count(),
        drawers
    );
    assert!(source.contains("refused.set(true);"));
}
