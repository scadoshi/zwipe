//! The app's swipe screens keep each source above the card: From and Remove's boards or a swipe
//! select's source in the From row, never by the dock.

const REMOVE: &str = include_str!("../src/lib/inbound/screens/deck/card/remove.rs");
const SELECT: &str = include_str!("../src/lib/inbound/screens/deck/components/swipe_select.rs");
const ADD: &str = include_str!("../src/lib/inbound/screens/deck/card/add.rs");

#[test]
fn each_source_sits_in_the_from_row_above_the_card() {
    for (name, screen) in [("Add", ADD), ("Remove", REMOVE), ("Swipe select", SELECT)] {
        let (_, row) = screen
            .split_once("div { class: \"swipe-source-row\",")
            .unwrap_or_else(|| panic!("{name} has a From row"));
        assert!(
            row.contains("span { class: \"swipe-source-chips\","),
            "{name} groups From and its chips"
        );
        assert!(
            !screen.contains("swipe-bottom-chips"),
            "{name} keeps no chips by the dock"
        );
    }
    let (_, row) = REMOVE
        .split_once("div { class: \"swipe-source-row\",")
        .unwrap_or_else(|| panic!("Remove's From row"));
    assert!(
        row.contains("for variant in BoardFilter::ALL"),
        "Remove's boards are in its From row"
    );
}
