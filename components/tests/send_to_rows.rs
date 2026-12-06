//! The Send to popup is a popout, the box of a kit panel: the panel's background and corner with the stronger
//! border the card details panel has, so it reads as the other panels. Once it isn't out, nothing
//! in it transitions, so the kit's chips can't outlive its hiding. Its decks wrap as chips, centered.

const SCREENS: &str = include_str!("../assets/screens/screens-b.css");

/// The declarations of the first rule whose selector is exactly `selector`, if there is one.
fn rule<'css>(css: &'css str, selector: &str) -> Option<&'css str> {
    let (_, rest) = css.split_once(&format!("\n{selector} {{"))?;
    let (body, _) = rest.split_once('}')?;
    Some(body)
}

/// The value `property` takes in `declarations`, if it is declared there.
fn value<'css>(declarations: &'css str, property: &str) -> Option<&'css str> {
    let prefix = format!("{property}:");
    declarations
        .lines()
        .find_map(|line| line.trim().strip_prefix(prefix.as_str()))
        .map(|v| v.trim().trim_end_matches(';'))
}

#[test]
fn the_popup_is_a_panel_s_box() {
    let popup = rule(SCREENS, ".popout").unwrap_or_default();
    assert_eq!(
        value(popup, "background-color"),
        Some("var(--bg-primary)"),
        "{popup}"
    );
    assert_eq!(
        value(popup, "border"),
        Some("1px solid var(--border-primary)"),
        "{popup}"
    );
    assert_eq!(
        value(popup, "border-radius"),
        Some("var(--panel-radius)"),
        "{popup}"
    );
}

#[test]
fn the_decks_wrap_centered() {
    let list = SCREENS
        .split_once(".send-to-list,\n.send-to-ghosts {")
        .and_then(|(_, rest)| rest.split_once('}'))
        .map_or("", |(body, _)| body);
    assert_eq!(value(list, "flex-wrap"), Some("wrap"), "{list}");
    assert_eq!(value(list, "justify-content"), Some("center"), "{list}");
}

#[test]
fn nothing_in_a_hidden_popup_transitions() {
    let hidden = rule(SCREENS, ".popout:not(.popout-placed) *").unwrap_or_default();
    assert_eq!(value(hidden, "transition"), Some("none"), "{hidden}");
}

#[test]
fn the_source_stays_unseen_while_the_popup_runs_back() {
    let landing = rule(SCREENS, ".popout-landing").unwrap_or_default();
    assert_eq!(value(landing, "opacity"), Some("0"), "{landing}");
}

#[test]
fn the_decks_wrap_the_same_whether_the_scrollbar_shows() {
    let body = rule(SCREENS, ".send-to-body > .panel-body").unwrap_or_default();
    assert_eq!(
        value(body, "scrollbar-gutter"),
        Some("stable both-edges"),
        "the scrollbar's room is kept on both edges: {body}"
    );
}
