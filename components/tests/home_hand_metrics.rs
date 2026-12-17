//! Home's hand sizes a covered card's strip from its resting label chip's box, which the kit's
//! `.stat-chip` and magic.css draw. The model holds that box as numbers of its own, so each one
//! that sets the chip's width or its place is held here against the sheet that draws it: a kit or
//! sheet change that moves the chip fails here instead of sliding a card over a label.

use zwipe_ui::screens::home::{
    CHIP_BORDER_PX, CHIP_CHAR_EM, CHIP_FONT_REM, CHIP_INSET, CHIP_LINE_EM, CHIP_PAD_X_REM,
    STRIP_MOST, TWO_ROW_CHIP_FONT_REM,
};

const MAGIC: &str = include_str!("../assets/magic.css");

/// The bodies of every top-level rule for exactly `selector` in `sheet`, one after another.
fn bodies(sheet: &str, selector: &str) -> String {
    let head = format!("\n{selector} {{");
    sheet
        .split(&head)
        .skip(1)
        .filter_map(|rest| rest.split_once('}'))
        .map(|(body, _)| body)
        .collect()
}

/// Fails unless some rule for `selector` in `sheet` holds `declaration`.
fn holds(sheet: &str, selector: &str, declaration: &str) {
    let body = bodies(sheet, selector);
    assert!(
        body.contains(declaration),
        "`{selector}` should hold `{declaration}`, and holds:{body}"
    );
}

#[test]
fn the_kit_draws_a_stat_chip_as_wide_as_the_hand_s_model_takes_it_to_be() {
    let kit = components::COMPONENTS_CSS;
    holds(
        kit,
        ":where(.stat-chip)",
        &format!("font-size: {CHIP_FONT_REM}rem;"),
    );
    holds(
        kit,
        ".stat-chip",
        &format!("border: {CHIP_BORDER_PX}px solid transparent;"),
    );
    // The side padding is the shorthand's last length, whatever stands above and below.
    let soft = bodies(kit, ":where(.stat-chip)");
    let padding = soft
        .lines()
        .find_map(|line| line.trim().strip_prefix("padding:"))
        .unwrap_or_default();
    assert!(
        padding.trim().ends_with(" var(--control-pad-x-sm);"),
        "a stat chip pads its sides --control-pad-x-sm: `{padding}`"
    );
    let declaration = format!("--control-pad-x-sm: {CHIP_PAD_X_REM}rem;");
    assert!(kit.contains(&declaration), "the kit sets `{declaration}`");
}

#[test]
fn the_hand_s_sheet_draws_a_resting_chip_as_the_model_places_it() {
    holds(
        MAGIC,
        ".home-hand-chip",
        &format!("line-height: {CHIP_LINE_EM};"),
    );
    holds(
        MAGIC,
        ".home-hand-labels",
        &format!("--chip-inset: {}cqi;", (CHIP_INSET * 100.0).round()),
    );
    holds(
        MAGIC,
        ".home-hand",
        &format!("--label-font: {CHIP_FONT_REM}rem;"),
    );
    holds(MAGIC, ".home-hand", "--chip-pad: var(--control-pad-x-sm);");
    holds(
        MAGIC,
        ".home-hand",
        &format!(
            "--chip-half: calc(var(--label-font) * {} + var(--space-1) + {CHIP_BORDER_PX}px);",
            CHIP_LINE_EM / 2.0
        ),
    );
    holds(
        MAGIC,
        r#".home-hand:where([data-rows="2"])"#,
        &format!("--label-char: calc(var(--label-font) * {CHIP_CHAR_EM});"),
    );
    holds(
        MAGIC,
        r#".home-hand:where([data-rows="2"])"#,
        &format!("--label-font: {TWO_ROW_CHIP_FONT_REM}rem;"),
    );
    holds(
        MAGIC,
        r#".home-hand:where([data-rows="2"])"#,
        &format!(
            "--chip-half: calc(var(--label-font) * {} + {CHIP_BORDER_PX}px);",
            CHIP_LINE_EM / 2.0
        ),
    );
    holds(
        MAGIC,
        r#".home-hand:where([data-rows="2"])"#,
        "--strip-base: calc(3 * var(--space-1) + 5px);",
    );
}

#[test]
fn a_strip_shows_at_most_the_model_s_share_of_a_card_and_never_less_than_its_least() {
    holds(
        MAGIC,
        ".home-hand-card",
        &format!(
            "--strip: min(var(--hand-w), max(var(--least), min(var(--hand-w) * {STRIP_MOST}, var(--least) + var(--row-extra))));"
        ),
    );
    holds(
        MAGIC,
        r#":where(.home-hand[data-rows="2"]) .home-hand-card"#,
        &format!(
            "max(var(--strip-least), min(var(--hand-w) * {STRIP_MOST}, var(--strip-least) + var(--spread)))"
        ),
    );
}
