//! A reader who scrolls the screen with the keyboard up keeps it where they put it when the
//! keyboard goes, and a press on a row there reaches the row.

/// The body of the script's top-level function that opens with `name`.
fn body(name: &str) -> &'static str {
    components::KEYBOARD_JS
        .split_once(name)
        .and_then(|(_, rest)| rest.split_once("\n    };"))
        .map_or("", |(body, _)| body)
}

/// The script's `focusin` listener.
fn focusin() -> &'static str {
    components::KEYBOARD_JS
        .split_once("document.addEventListener(\"focusin\", () => {")
        .and_then(|(_, rest)| rest.split_once("\n    });"))
        .map_or("", |(body, _)| body)
}

#[test]
fn only_a_scroll_after_a_finger_moved_is_the_readers() {
    let js = components::KEYBOARD_JS;
    assert!(
        js.contains("document.addEventListener(\"touchmove\", () => { dragged = true; }"),
        "{js}"
    );
    assert!(
        js.contains("if (dragged && held && event.target === held.area) held.placed = true;"),
        "{js}"
    );
    let scroll = body("const scrollBox = (box, top, least = top) => {");
    let cleared = scroll.find("dragged = false;");
    assert!(
        cleared.is_some() && cleared < scroll.find("box.scrollTo("),
        "the script's own scroll is not the reader's: {scroll}"
    );
    let focus = focusin();
    assert!(focus.contains("if (field) dragged = false;"), "{focus}");
}

#[test]
fn a_screen_the_reader_placed_stays_put() {
    let update = body("const update = () => {");
    let placed = update.find("if (placed) return;");
    assert!(
        placed.is_some() && placed < update.find("area.scrollTo({ top })"),
        "the scroll back is skipped: {update}"
    );
    let reveal = body("const reveal = () => {");
    let held = reveal.find("if (!sheet && held && held.placed) return;");
    assert!(
        held.is_some() && held < reveal.find("scrollBox(box, "),
        "no resize takes it back to the field: {reveal}"
    );
    let focus = focusin();
    let anew = focus.find("if (field && held && held.placed) held = null;");
    assert!(
        anew.is_some() && anew < focus.find("const area = "),
        "the next field starts from the reader's place: {focus}"
    );
}

/// A pressed row takes focus before its click, so a scroll in the listener would move the row
/// out from under the press.
#[test]
fn a_row_taking_focus_moves_nothing_before_its_click() {
    let focus = focusin();
    let (now, later) = focus.split_once("setTimeout(").unwrap_or_default();
    assert_eq!(now.matches("update();").count(), 1, "{focus}");
    assert!(now.contains("if (field) update();"), "{focus}");
    assert!(later.contains("update();"), "{focus}");
    assert!(
        components::KEYBOARD_JS
            .contains("document.addEventListener(\"focusout\", () => setTimeout(update, 100));"),
        "leaving a field is answered after the click"
    );
}

/// The header's script ignores a scroll from past the box's end, which is where the room's going
/// leaves it.
#[test]
fn the_header_hears_where_the_box_rests_once_the_room_is_gone() {
    let update = body("const update = () => {");
    let room = update.find("roomy.style.paddingBottom = \"\";");
    assert!(
        room.is_some()
            && room
                < update
                    .find("requestAnimationFrame(() => box.dispatchEvent(new Event(\"scroll\")));"),
        "{update}"
    );
}
