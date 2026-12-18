//! A bar's number sits on a 55% tint of the bar's hue; on a light theme the
//! page text cannot reach 4.5:1 there, so light themes darken the number.

const MAGIC: &str = include_str!("../assets/magic.css");

#[test]
fn light_themes_darken_the_bar_number() {
    let rule = MAGIC
        .split("[class*=\"theme-\"][class*=\"-light\"] .data-bar-value {")
        .nth(1)
        .expect("light themes need their own .data-bar-value color");
    let body = rule.split('}').next().unwrap_or_default();
    assert!(
        body.contains("color-mix(in srgb, var(--text-primary)") && body.contains("#000"),
        "the light-theme bar number is the text color mixed toward black"
    );
}
