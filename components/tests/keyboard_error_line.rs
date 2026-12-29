//! Pressing back into a box marked bad brings its red line above the on-screen keyboard with it.

/// The body of the script's top-level function that opens with `name`.
fn body(name: &str) -> &'static str {
    components::KEYBOARD_JS
        .split_once(name)
        .and_then(|(_, rest)| rest.split_once("\n    };"))
        .map_or("", |(body, _)| body)
}

#[test]
fn a_bad_box_ends_where_its_red_line_does() {
    let end = body("const endOf = (field, { bottom }) => {");
    assert!(
        end.contains("if (!field.matches(\"input.input-error\")) return bottom;")
            && end.contains("querySelectorAll(\".message-error\")")
            && end.contains("return near ? near.bottom : bottom;"),
        "{end}"
    );
}

#[test]
fn a_field_is_placed_by_that_end() {
    let reveal = body("const reveal = () => {");
    let (_, placed) = reveal
        .split_once("const end = endOf(field, rect);")
        .unwrap_or_default();
    assert_eq!(placed.matches("scrollBox(box, ").count(), 3, "{reveal}");
    assert!(!placed.contains("rect.bottom"), "{reveal}");
}
