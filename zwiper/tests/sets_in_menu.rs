//! Sets is a menu entry, signed in and signed out, and the screen header holds only Back and the
//! card search.

#[test]
fn the_header_has_no_sets_button_and_the_menu_lists_sets() {
    let header = include_str!("../src/lib/inbound/components/screen_header.rs");
    let menu = include_str!("../src/lib/inbound/components/navigation/menu.rs");
    let css = include_str!("../assets/main.css");
    assert!(
        !header.contains("Router::Sets") && !header.contains("SetsGlyph"),
        "the header holds no Sets button"
    );
    assert!(
        !css.contains("app-nav-sets"),
        "no rules for a header Sets button"
    );
    assert!(
        menu.contains("Section::Sets => Router::Sets {}"),
        "the signed-in menu's Sets entry opens the Sets page"
    );
    assert!(
        menu.contains("(Section::Sets.label(), Router::Sets {})"),
        "the signed-out menu lists Sets"
    );
}
