//! The app's swipe screens keep each source above the card: From and Remove's board or a swipe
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
    let row = row
        .split_once("SwipeConfirmChip")
        .map_or(row, |(row, _)| row);
    assert!(
        row.contains("\"{board_filter.label()}\"")
            && row.contains("Action::PickBoard(board_filter.next())"),
        "Remove's From row is one chip naming the board, a tap stepping to the next, as Add's: {row}"
    );
    assert!(
        !row.contains("BoardFilter::ALL"),
        "Remove's From row lists no boards side by side: {row}"
    );
}
