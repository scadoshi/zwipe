//! The wide deck page's dock is two docks side by side, as the swipe screens pair theirs: the
//! deck's own (Edit, Clone, Share, the cart) on the left, then the cards' (Add, Remove, the
//! filter, Undo) on the right, nearest the edge.

const BODY: &str = include_str!("../src/lib/inbound/screens/deck/view/body.rs");
const PAGE: &str = include_str!("../src/lib/inbound/screens/deck/view/page.rs");

#[test]
fn the_wide_deck_dock_pairs_the_deck_dock_then_the_cards_dock() {
    let (_, wide) = BODY
        .split_once(r#"div { class: "web-dock-pair","#)
        .unwrap_or_else(|| panic!("the wide dock is a pair"));
    let (pair, _) = wide
        .split_once("CardFilterPanel {")
        .unwrap_or_else(|| panic!("the pair ends before the filter panel"));
    let (deck, cards) = pair
        .split_once("CartDockButton {")
        .unwrap_or_else(|| panic!("the deck's dock holds the cart"));
    assert!(
        deck.contains(r#"div { class: "action-dock","#) && deck.contains("{dock_tail}"),
        "the deck's dock comes first, on the left: {deck}"
    );
    assert!(
        !deck.contains("{dock_lead}") && !deck.contains("DockFilter {"),
        "nothing of the cards' sits left of the deck's buttons: {deck}"
    );
    let (lead, rest) = cards
        .split_once("{dock_lead}")
        .unwrap_or_else(|| panic!("the cards' dock comes second, on the right"));
    assert!(
        lead.contains(r#"div { class: "action-dock","#),
        "the cards' dock is its own dock: {lead}"
    );
    assert!(
        rest.contains("DockFilter {") && rest.contains("{cards_dock_tail}"),
        "{rest}"
    );
}

#[test]
fn undo_sits_with_the_cards_and_the_deck_tail_is_the_deck_s_own() {
    let (_, tail) = PAGE
        .split_once("\n            dock_tail: rsx! {")
        .unwrap_or_else(|| panic!("the page hands a deck tail"));
    let (tail, _) = tail
        .split_once("extra: rsx! {")
        .unwrap_or_else(|| panic!("the tail ends before extra"));
    assert!(
        !tail.contains(r#""aria-label": "Undo""#),
        "Undo is the cards' own: {tail}"
    );
    assert!(
        tail.contains("EditIcon") && tail.contains("CloneIcon") && tail.contains("ShareIcon"),
        "{tail}"
    );
}
