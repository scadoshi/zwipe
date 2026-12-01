//! The Send to popup is a fixed panel over the page, so the page's panel lift leaves its inner card alone: a lifted card would slide out from under the popup's own border.

const WEB: &str = include_str!("../assets/web.css");

#[test]
fn the_panel_lift_skips_the_send_to_popup() {
    let lifts: Vec<&str> = WEB
        .lines()
        .filter(|line| {
            line.contains(".web-main :is(.panel-card,") && line.contains(":hover:not(:is(")
        })
        .collect();
    assert_eq!(lifts.len(), 2, "the shadow rule and the rise rule");
    for line in lifts {
        assert!(
            line.contains(".send-to-popup) *)"),
            "the lift leaves the popup's card alone: {line}"
        );
    }
}
