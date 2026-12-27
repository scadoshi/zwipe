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
fn a_deck_that_cant_load_offers_retry() {
    const DRAWN: &str = "LoadFailed { message: deck_cards::LOAD_FAILED, on_retry: move |()| driver.dispatch(Action::Retry) }";
    for (screen, source) in SCREENS {
        assert!(
            source.contains("Status::Failed") && source.contains(DRAWN),
            "{screen} draws no Retry when its deck can't load"
        );
    }
}
