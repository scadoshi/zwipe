//! With the keyboard up a page stops at its end, and the header is back where the reader had it
//! once the keyboard goes.

/// The body of the script's top-level function that opens with `name`.
fn body(name: &str) -> &'static str {
    components::KEYBOARD_JS
        .split_once(name)
        .and_then(|(_, rest)| rest.split_once("\n    };"))
        .map_or("", |(body, _)| body)
}

#[test]
fn a_window_moved_under_the_keyboard_goes_back_once_the_finger_is_up() {
    let js = components::KEYBOARD_JS;
    assert!(
        js.contains(r#"for (const type of ["touchstart", "touchend", "touchcancel", "scroll"]) {"#),
        "{js}"
    );
    let settle = body("const settleWindow = (event) => {");
    let waits = settle.find("clearTimeout(settling);");
    let guard = settle.find("if (touching || !field || !wasUp || !moved) return;");
    let back = settle.find("window.scrollTo(0, 0);");
    assert!(
        waits.is_some() && waits < guard && guard < back,
        "never under a held finger or with the keyboard down: {settle}"
    );
    assert!(
        settle.contains("const top = box.scrollTop + moved;")
            && settle.contains("box.scrollTop = top;"),
        "the field's box scrolls as far as the window had: {settle}"
    );
    assert!(
        settle.contains("roomy = box;"),
        "the room goes when the keyboard does: {settle}"
    );
}

#[test]
fn the_header_is_placed_only_on_a_screen_the_reader_left_alone() {
    let update = body("const update = () => {");
    let placed = update.find("if (placed) return;");
    let header = update.find("placeHeader(area, top, header, pushed);");
    assert!(placed.is_some() && placed < header, "{update}");
    let place = body("const placeHeader = (area, top, header, pushed) => {");
    let cleared = place.find(r#"area.style.paddingBottom = "";"#);
    assert!(
        cleared.is_some() && place.find("area.dispatchEvent(") < cleared,
        "the room it needs is gone again: {place}"
    );
    assert!(
        components::KEYBOARD_JS.contains(r#"querySelector(":scope > .header-hides")"#),
        "the header as it stood when the field took focus"
    );
}
