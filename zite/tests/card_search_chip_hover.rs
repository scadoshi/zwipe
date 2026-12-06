//! zwipe.net's card search glass, a label, takes a finger in the same 44px tap box as the site's
//! buttons and store icons.

#[test]
fn a_finger_gets_the_glass_s_44px_tap_box_as_the_store_icons_do() {
    let css = include_str!("../assets/style.css");
    let (_, coarse) = css
        .split_once("@media (pointer: coarse) {")
        .unwrap_or_else(|| panic!("the touch block"));
    for opening in [
        ":where(button, [role=\"button\"], .chip, .chip-xs, a.nav-cta, a.panel-action, a.nav-brand, .card-search-label) {",
        ":is(button, [role=\"button\"], .chip, .chip-xs, a.nav-cta, a.panel-action, a.nav-brand, .card-search-label)::after {",
    ] {
        assert!(
            coarse.contains(opening),
            "the glass, a label, joins the tap box: {opening}"
        );
    }
}
