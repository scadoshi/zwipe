//! The wide deck page's dock is two docks side by side, as the swipe screens pair theirs: the
//! cards' (Add, Remove, the filter, Undo), then the deck's own (Edit, Clone, Share, the cart).

const BODY: &str = include_str!("../src/lib/inbound/screens/deck/view/body.rs");
const PAGE: &str = include_str!("../src/lib/inbound/screens/deck/view/page.rs");

#[test]
fn the_wide_deck_dock_pairs_the_cards_dock_and_the_deck_dock() {
    let (_, wide) = BODY
        .split_once(r#"div { class: "web-dock-pair","#)
        .unwrap_or_else(|| panic!("the wide dock is a pair"));
    let (cards, rest) = wide
        .split_once("{cards_dock_tail}")
        .unwrap_or_else(|| panic!("the cards' dock ends with the cards' tail"));
    assert!(
        cards.contains("{dock_lead}") && cards.contains("DockFilter {"),
        "{cards}"
    );
    let (deck, _) = rest
        .split_once("CardFilterPanel {")
        .unwrap_or_else(|| panic!("the pair ends before the filter panel"));
    assert!(
        deck.contains(r#"div { class: "action-dock","#)
            && deck.contains("{dock_tail}")
            && deck.contains("buy::CART_LABEL"),
        "the deck's dock holds the deck's buttons and the cart: {deck}"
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
