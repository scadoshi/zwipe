//! Every wide swipe screen names itself in text in its own color at its top left, then its From
//! row: Add's source, Remove's board and Swipe select's source all sit above the card, none by
//! the dock, and the row wraps rather than running off a narrow window.

#![expect(
    clippy::unwrap_used,
    reason = "test helpers: a missing rule fails the test"
)]

const ADD: &str = include_str!("../src/lib/inbound/screens/deck/cards/add.rs");
const REMOVE: &str = include_str!("../src/lib/inbound/screens/deck/cards/remove.rs");
const SELECT: &str = include_str!("../src/lib/inbound/cards/swipe_select.rs");
const SETS: &str = include_str!("../src/lib/inbound/screens/sets.rs");
const CONFIRM: &str = include_str!("../src/lib/inbound/cards/swipe_confirm.rs");
const WEB_CSS: &str = include_str!("../assets/web.css");
const SCREENS_CSS: &str = include_str!("../assets/sheets/07-screens.css");

/// The declarations of the first rule whose selector is exactly `selector` in `css`.
fn rule<'css>(css: &'css str, selector: &str) -> &'css str {
    let (_, rest) = css.split_once(&format!("{selector} {{")).unwrap();
    rest.split_once('}').unwrap().0
}

#[test]
fn each_source_sits_in_the_from_row_above_the_card() {
    for (name, screen) in [("Add", ADD), ("Remove", REMOVE), ("Swipe select", SELECT)] {
        assert!(screen.contains("SwipeSourceRow {"), "{name} has a From row");
        assert!(
            !screen.contains("swipe-bottom-chips"),
            "{name} keeps no chips by the dock"
        );
    }
    let (_, row) = REMOVE
        .split_once("SwipeSourceRow {")
        .unwrap_or_else(|| panic!("Remove's From row"));
    let row = row
        .split_once("\n                        }\n")
        .map_or(row, |(row, _)| row);
    assert!(
        row.contains("\"{view.label()}\"") && row.contains("board_filter.set(view.next())"),
        "Remove's From row is one chip naming the board, a tap stepping to the next, as Add's: {row}"
    );
    assert!(
        !row.contains("BoardFilter::"),
        "Remove's From row lists no boards side by side: {row}"
    );
}

#[test]
fn the_title_is_text_in_the_screen_s_color_not_a_tag() {
    let (_, title) = CONFIRM
        .split_once("pub fn SwipeTitle(")
        .unwrap_or_else(|| panic!("the title"));
    let title = title.split_once("\n}").map_or("", |(body, _)| body);
    assert!(title.contains("class: \"web-screen-title\""), "{title}");
    assert!(
        !title.contains("stat-chip"),
        "the title is no chip: {title}"
    );
    let css = rule(WEB_CSS, "\n.web-screen-title");
    assert!(css.contains("color: var(--tone-ink);"), "{css}");
}

#[test]
fn set_swipe_names_itself_as_the_others_do() {
    assert!(
        SETS.contains(
            "SwipeScreenChips { title: title.clone(), tone: Role::Primary, confirm: None }"
        ),
        "set swipe's title line"
    );
}

#[test]
fn the_from_row_wraps_with_its_chips_together() {
    let row = rule(SCREENS_CSS, "\n.swipe-source-row");
    assert!(row.contains("flex-wrap: wrap;"), "{row}");
    let chips = rule(SCREENS_CSS, "\n.swipe-source-chips");
    assert!(
        chips.contains("display: flex;") && chips.contains("flex-wrap: wrap;"),
        "{chips}"
    );
}
