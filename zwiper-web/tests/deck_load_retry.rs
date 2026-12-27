//! A deck that can't load says so with a Retry on every screen that edits it, on the web and in
//! the app: each draws the shared `LoadFailed` with the deck page's words and sends its model's
//! Retry.

/// Every source that draws a deck's load failure in place of a screen that changes the deck.
const SCREENS: [(&str, &str); 4] = [
    (
        "Remove on the web",
        include_str!("../src/lib/inbound/screens/deck/cards/remove.rs"),
    ),
    (
        "Remove in the app",
        include_str!("../../zwiper/src/lib/inbound/screens/deck/card/remove.rs"),
    ),
    (
        "Edit on the web",
        include_str!("../src/lib/inbound/screens/deck/form.rs"),
    ),
    (
        "Edit in the app",
        include_str!("../../zwiper/src/lib/inbound/screens/deck/components/deck_form.rs"),
    ),
];

#[test]
fn add_and_export_offer_retry_for_the_deck() {
    const ADD: [&str; 2] = [
        include_str!("../src/lib/inbound/screens/deck/cards/add.rs"),
        include_str!("../../zwiper/src/lib/inbound/screens/deck/card/add.rs"),
    ];
    const EXPORT: [&str; 2] = [
        include_str!("../src/lib/inbound/screens/deck/export.rs"),
        include_str!("../../zwiper/src/lib/inbound/screens/deck/export.rs"),
    ];
    for add in ADD {
        assert!(add.contains("Some(message) = load_failure"), "the pile");
        assert!(
            add.contains("drawer: deck_drawer, on_retry: deck_retry }"),
            "the Deck drawer"
        );
    }
    for export in EXPORT {
        assert!(export.contains("on_retry: move |()| driver.dispatch(Action::Load(deck_id))"));
    }
}

#[test]
fn a_deck_that_cant_load_offers_retry() {
    const DRAWN: &str = "LoadFailed { message: deck_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }";
    for (screen, source) in SCREENS {
        assert!(
            source.contains("Status::Failed") && source.contains(DRAWN),
            "{screen} draws no Retry when its deck can't load"
        );
    }
}
