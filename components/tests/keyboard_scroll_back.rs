//! When the on-screen keyboard goes down, the screen's content scrolls back to where it was
//! before the first field took focus, so the header that slid up with the reveal comes back and
//! nothing stays shifted under the status bar.

#[test]
fn the_keyboard_going_down_scrolls_the_content_back() {
    let js = components::KEYBOARD_JS;
    let focus = js
        .split_once("document.addEventListener(\"focusin\", () => {")
        .map_or("", |(_, rest)| rest);
    assert!(
        focus.contains("const area = field && !held ? field.closest(\".screen-content\") : null;"),
        "the first focus holds its screen content: {focus}"
    );
    assert!(
        focus.contains("if (area) held = { area, top: area.scrollTop, at: performance.now() };")
    );
    let update = js
        .split_once("const update = () => {")
        .and_then(|(_, rest)| rest.split_once("};"))
        .map_or("", |(body, _)| body);
    assert!(update.contains("if (!field && held) {"), "{update}");
    assert!(
        update.contains("if (area.isConnected && area.scrollTop !== top) area.scrollTo({ top });"),
        "{update}"
    );
}
