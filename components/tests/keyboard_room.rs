//! A field near the end of its page stays in view above the on-screen keyboard: its box gets the
//! room it lacks to scroll that far, and gives it back once the keyboard goes down.

/// The body of `const NAME = () => {` in the keyboard's script.
fn body(name: &str) -> &'static str {
    components::KEYBOARD_JS
        .split_once(name)
        .and_then(|(_, rest)| rest.split_once("\n    };"))
        .map_or("", |(body, _)| body)
}

#[test]
fn a_box_too_near_its_end_gets_the_room_it_lacks() {
    let scroll = body("const scrollBox = (box, top, least = top) => {");
    let room = scroll.find("box.style.paddingBottom = ");
    assert!(
        room.is_some() && room < scroll.find("box.scrollTo({ top, behavior: \"smooth\" });"),
        "the room comes before the scroll it is for: {scroll}"
    );
    let reveal = body("const reveal = () => {");
    assert_eq!(reveal.matches("scrollBox(box, ").count(), 3, "{reveal}");
    assert!(
        !reveal.contains("box.scrollTo(") && !reveal.contains("box.scrollBy("),
        "every scroll to a field goes through it: {reveal}"
    );
    assert!(
        body("const update = () => {").contains("roomy.style.paddingBottom = \"\";"),
        "and the room goes with the keyboard"
    );
}

#[test]
fn the_window_s_own_move_is_counted_once_and_taken_back() {
    let js = components::KEYBOARD_JS;
    assert!(
        js.contains("const shownTop = () => (viewport ? viewport.pageTop - window.scrollY : 0);")
            && !js.contains("viewport.offsetTop"),
        "{js}"
    );
    assert!(
        js.contains(
            "if (window.scrollY && performance.now() - focusedAt < 2 * SETTLE_MS) update();"
        ) && js.contains("document.addEventListener(\"touchstart\", () => { focusedAt = 0; }"),
        "only the browser's own move, never the reader's drag: {js}"
    );
}

/// On a page shorter than its box, the first of the room only fills the box.
#[test]
fn the_room_is_measured_again_until_the_box_can_scroll_that_far() {
    let scroll = body("const scrollBox = (box, top, least = top) => {");
    let (before, after) = scroll
        .split_once("const short = least - (box.scrollHeight - box.clientHeight);")
        .unwrap_or_default();
    assert!(
        before.contains("for (let tries = 0; tries < 8; tries++) {")
            && after.trim_start().starts_with("if (short <= 0) break;"),
        "{scroll}"
    );
}
