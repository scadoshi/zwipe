//! A keyboard that goes down under a field that keeps focus (iOS's Done bar, Android's Back)
//! counts as leaving the field, so a form hears its blur and shows the field's error line.

#[test]
fn the_keyboard_going_down_under_a_focused_field_blurs_it() {
    let update = components::KEYBOARD_JS
        .split_once("const update = () => {")
        .and_then(|(_, rest)| rest.split_once("};"))
        .map_or("", |(body, _)| body);
    assert!(
        update.contains("if (field && wasUp && !up && width === upWidth) field.blur();"),
        "a field still focused as the keyboard drops is blurred: {update}"
    );
    assert!(
        update.contains("wasUp = up;"),
        "the keyboard's state is kept for the next update: {update}"
    );
}
