//! Every deck form panel opens its first field the fields' own padding under the rule, as Profile
//! does: Budget's and Tags' first fields carry no top margin, in the form and in its ghost, and a
//! panel that ends on a box keeps the same foot as one that ends on a chip row.

/// The deck form's fields.
const FIELDS: &str = include_str!("../src/lib/inbound/screens/deck/form/fields.rs");

/// The deck form's ghost.
const GHOST: &str = include_str!("../src/lib/inbound/screens/deck/skeletons.rs");

/// The web app's own sheet.
const WEB_CSS: &str = include_str!("../assets/web.css");

/// What follows `marker` in `src`, up to the next line break past it.
fn line_after<'src>(src: &'src str, marker: &str) -> &'src str {
    let rest = src.split_once(marker).map_or("", |(_, rest)| rest);
    let rest = rest.trim_start_matches(|c: char| c != '\n').trim_start();
    rest.lines().next().unwrap_or_default()
}

#[test]
fn budget_and_tags_open_their_first_field_as_profile_does() {
    for panel in ["\"Profile\" }", "\"Budget\" }", "\"Tags\" }"] {
        let first = line_after(
            FIELDS.split_once(panel).map_or("", |(_, rest)| rest),
            r#"div { class: "web-form-fields","#,
        );
        assert!(
            !first.contains("margin-top"),
            "{panel}'s first field: {first}"
        );
    }
}

#[test]
fn the_ghost_opens_budget_and_tags_the_same_way() {
    let budget = line_after(GHOST, "GhostFormPanel { chars: 6,");
    assert_eq!(budget, "div {", "Budget's first ghost field");
    let tags = line_after(GHOST, "for (i, chars) in [9, 11].into_iter().enumerate() {");
    assert!(
        tags.contains(r#"style: if i > 0 { "margin-top: var(--space-4);" } else { "" },"#),
        "only the second ghost tag field takes the gap: {tags}"
    );
}

#[test]
fn a_panel_that_ends_on_a_box_keeps_a_chip_row_s_foot() {
    assert!(
        WEB_CSS.contains(
            ".web-deck-form .web-form-fields > :last-child > .input-clear-wrap:last-child {\n    margin-bottom: var(--space-2);\n}"
        ),
        "the price box's foot matches the chip rows' 8px"
    );
}
