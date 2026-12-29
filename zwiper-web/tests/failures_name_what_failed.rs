//! A failed Commanders add or remove, setting, username or undo says what failed, on the web and in
//! the app, and a change the page already shows raises no popup.

/// Each source that saves one of these, and the calls in it that name their failure.
const NAMED: [(&str, &str, &[&str]); 11] = [
    (
        "Commanders on the web",
        include_str!("../src/lib/inbound/screens/commanders/maybeboard.rs"),
        &["add_commander_maybeboard", "remove_commander_maybeboard"],
    ),
    (
        "Suggested on the web",
        include_str!("../src/lib/inbound/screens/playstyle/suggestions.rs"),
        &["add_commander_maybeboard"],
    ),
    (
        "Suggested in the app",
        include_str!("../../zwiper/src/lib/inbound/screens/commanders/suggested.rs"),
        &["add_commander_maybeboard"],
    ),
    (
        "Settings on the web",
        include_str!("../src/lib/inbound/screens/config/mod.rs"),
        &["update_preferences"],
    ),
    (
        "Themes on the web",
        include_str!("../src/lib/inbound/screens/config/themes.rs"),
        &["update_preferences"],
    ),
    (
        "Settings in the app",
        include_str!("../../zwiper/src/lib/inbound/components/theme_save.rs"),
        &["update_preferences"],
    ),
    (
        "Username on the web",
        include_str!("../src/lib/inbound/screens/account/change_field.rs"),
        &["change_username"],
    ),
    (
        "Username in the app",
        include_str!("../../zwiper/src/lib/inbound/screens/account/driver.rs"),
        &["change_username"],
    ),
    (
        "A deck's Undo on the web",
        include_str!("../src/lib/inbound/screens/deck/cards/editor.rs"),
        &["undo"],
    ),
    (
        "Add's Undo on the web",
        include_str!("../src/lib/inbound/screens/deck/cards/add.rs"),
        &["undo_skip", "undo_add"],
    ),
    (
        "Add's Undo in the app",
        include_str!("../../zwiper/src/lib/inbound/screens/deck/card/add.rs"),
        &["undo_skip", "undo_add"],
    ),
];

#[test]
fn a_failed_save_names_what_failed() {
    for (screen, source, ops) in NAMED {
        let calls: String = source.split_whitespace().collect();
        for op in ops {
            assert!(
                calls.contains(&format!(".try_run_saying(\"{op}\",")),
                "{screen} saves {op} by name"
            );
            for unnamed in [".run", ".try_run"] {
                assert!(
                    !calls.contains(&format!("{unnamed}(\"{op}\",")),
                    "{screen}: a failed {op} would only say something went wrong"
                );
            }
        }
    }
}

#[test]
fn the_web_raises_no_popup_for_a_row_that_comes_or_goes() {
    let commanders = include_str!("../src/lib/inbound/screens/commanders/maybeboard.rs");
    let deck = include_str!("../src/lib/inbound/screens/deck/cards/editor.rs");
    let quick_add = include_str!("../src/lib/inbound/screens/deck/cards/quick_add.rs");
    for gone in ["\"Removed\"", "\"Added "] {
        assert!(!commanders.contains(gone), "Commanders still says {gone}");
    }
    assert!(!deck.contains("\"Card removed\""), "a deck still says it");
    assert!(
        quick_add.contains("\"Added {card_name}\""),
        "a deck's Quick add keeps its own"
    );
}
