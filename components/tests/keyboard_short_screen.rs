//! A field on a screen that never scrolls still comes out from under the on-screen keyboard, and
//! brings the button it goes with.

/// The body of `const NAME = () => {` in the keyboard's script.
fn body(name: &str) -> &'static str {
    components::KEYBOARD_JS
        .split_once(name)
        .and_then(|(_, rest)| rest.split_once("\n    };"))
        .map_or("", |(body, _)| body)
}

#[test]
fn a_screen_that_never_scrolls_is_lifted_and_put_back() {
    let lift = body("const lift = (field) => {");
    assert!(
        lift.contains("overflowY !== \"hidden\") return false;")
            && lift.contains("endOf(field, rect) - moved")
            && lift.contains("Math.max(0, Math.min(under, room))"),
        "never past the header, and from where the screen rests: {lift}"
    );
    let reveal = body("const reveal = () => {");
    let lifted = reveal.find("if (sheet || (up && lift(field))) return;");
    assert!(
        lifted.is_some() && lifted < reveal.find("field.scrollIntoView("),
        "{reveal}"
    );
    let update = body("const update = () => {");
    assert!(
        update.contains("if (lifted && !up) {") && update.contains("ease(screen, 0);"),
        "it comes down with the keyboard: {update}"
    );
}

#[test]
fn the_note_brings_send_along() {
    let end = body("const endOf = (field, { bottom }) => {");
    let partner = end.find("document.getElementById(field.dataset.keepWith || \"\")");
    assert!(
        partner.is_some() && partner < end.find("input.input-error"),
        "{end}"
    );
    let source = include_str!("../src/tune/reason_box.rs");
    assert!(
        source.contains("\"data-keep-with\": SEND_ID,") && source.contains("id: SEND_ID,"),
        "the note names Send"
    );
}
