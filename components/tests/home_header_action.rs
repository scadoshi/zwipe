//! The home panels' header buttons (Create deck, All decks) sit on whole pixels: their box spans
//! the header and centers them, where a translate of half their height would land their borders
//! on a half pixel that a 1x screen smears into two faint rows.

const MAGIC: &str = include_str!("../assets/magic.css");

/// The declarations of the rule whose selector is exactly `selector`.
fn rule(selector: &str) -> Option<&'static str> {
    let start = MAGIC.find(&format!("\n{selector} {{"))?;
    let body = MAGIC.get(start..)?;
    let open = body.find('{')?;
    let close = body.find('}')?;
    body.get(open.checked_add(1)?..close)
}

#[test]
fn the_home_header_action_centers_without_a_transform() {
    let body = rule(".home-panel-header-action").unwrap();
    assert!(!body.contains("transform"), "no translate in {body:?}");
    for declaration in ["top: 0;", "bottom: 0;", "align-items: center;"] {
        assert!(body.contains(declaration), "{declaration} in {body:?}");
    }
}
