//! An import runs to its end when its page goes, and its answer then touches nothing of the page's.

/// The import drawer's source.
const IMPORT: &str = include_str!("../src/lib/inbound/screens/deck/import.rs");

#[test]
fn an_import_left_before_its_answer_still_lands() {
    assert_eq!(
        IMPORT
            .matches("self.root.write(Some((deck_id, deck_id)), async move {")
            .count(),
        2,
        "the list's import and the link's"
    );
    assert!(
        !IMPORT.contains(" spawn("),
        "an import would end with its page"
    );
    assert!(
        IMPORT.contains("if self.mounted.get() || matches!(effect, Effect::ClearUndo(_)) {"),
        "a gone deck would move a user who has left"
    );
    let (before, _) = IMPORT
        .split_once("self.on_imported.call(());")
        .expect("the page reads its deck again");
    assert!(before.trim_end().ends_with("if self.mounted.get() {"));
    assert!(IMPORT.contains("use_drop(move || driver.root.leave());"));
}
