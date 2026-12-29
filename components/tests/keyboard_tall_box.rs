//! A box of lines in a drawer, such as Import's decklist, ends above the on-screen keyboard with
//! the line being typed in view, and takes its own height back when the keyboard goes.

/// The body of the script's top-level function that opens with `name`.
fn body(name: &str) -> &'static str {
    components::KEYBOARD_JS
        .split_once(name)
        .and_then(|(_, rest)| rest.split_once("\n    };"))
        .map_or("", |(body, _)| body)
}

#[test]
fn a_drawer_whose_content_fits_scrolls_too_but_only_under_the_keyboard() {
    let scroller = body("const scrollerIn = (field, root, still) => {");
    let overflowing = scroller.find("if (el.scrollHeight > el.clientHeight) return el;");
    assert!(
        overflowing.is_some() && overflowing < scroller.find("return still ? fits : null;"),
        "a box that already scrolls comes first: {scroller}"
    );
    let reveal = body("const reveal = () => {");
    assert!(
        reveal.contains("scrollerIn(field, sheet || document.documentElement, sheet && up)"),
        "{reveal}"
    );
}

#[test]
fn a_box_of_lines_is_held_to_what_shows_before_it_is_placed() {
    let reveal = body("const reveal = () => {");
    let (before, after) = reveal
        .split_once("if (up && field.matches(\"textarea\")) fit(field, to - from - 16);")
        .unwrap_or_default();
    assert!(
        before.contains("const to = ")
            && after
                .trim_start()
                .starts_with("const rect = field.getBoundingClientRect();"),
        "{reveal}"
    );
    let fit = body("const fit = (area, room) => {");
    assert!(
        fit.contains("Math.min(fitted.height, room)")
            && fit.contains("transition: \"none\"")
            && fit.contains("showCursor(area);"),
        "from its own height each time, its cursor in view: {fit}"
    );
}

#[test]
fn it_takes_its_own_height_back_before_the_next_field_is_placed() {
    let update = body("const update = () => {");
    let back = update.find(
        "Object.assign(fitted.area.style, { minHeight: \"\", maxHeight: \"\", transition: \"\" });",
    );
    assert!(
        back.is_some() && back < update.find("if (up) reveal();"),
        "{update}"
    );
}
