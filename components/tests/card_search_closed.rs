//! The header's card search at rest is out of sight over the header's own buttons, so nothing in
//! its field takes a press. A filled field's ✕ turns presses back on for itself, so the closed
//! rule has to reach it and win over that.

/// The declarations of the rule whose selector is exactly `selector` in `css`.
fn rule<'css>(css: &'css str, selector: &str) -> Option<&'css str> {
    let (_, rest) = css.split_once(&format!("\n{selector} {{"))?;
    rest.split_once('}').map(|(body, _)| body)
}

/// The classes and pseudo-classes in `selector`, which decide between rules with no id.
fn classes(selector: &str) -> usize {
    selector
        .replace(":focus-within", ".focus")
        .matches('.')
        .count()
}

#[test]
fn a_closed_header_search_takes_no_press_anywhere_in_its_field() {
    let closed = ".card-search-header .card-search-slot:not(:focus-within) .card-search-field *";
    let body = rule(components::MAGIC_CSS, closed);
    assert!(
        body.is_some_and(|body| body.contains("pointer-events: none;")),
        "{closed}: {body:?}"
    );
    let filled = ".input-clear-wrap.has-text > .input-clear-btn";
    assert!(
        classes(closed) > classes(filled),
        "{closed} wins over {filled}"
    );
}
