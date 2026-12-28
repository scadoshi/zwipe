//! A color's fill in a bar of colors: Home's, a deck's and Playstyle's all take theirs here, one of
//! `--mana-white` through `--mana-green`, or a muted neutral for colorless.

use zwipe_core::domain::card::scryfall_data::colors::Color;

/// The colorless fill, which has no mana variable.
const COLORLESS_FILL: &str = "var(--text-muted)";

/// The CSS custom property holding `color`'s mana fill, `--mana-white` through
/// `--mana-green`.
fn mana_var(color: Color) -> &'static str {
    match color {
        Color::White => "--mana-white",
        Color::Blue => "--mana-blue",
        Color::Black => "--mana-black",
        Color::Red => "--mana-red",
        Color::Green => "--mana-green",
    }
}

/// The mana pip class suffix and the fill for `color`, colorless when `None`: `("w",
/// "var(--mana-white)")` through `("g", "var(--mana-green)")`, then `("c", COLORLESS_FILL)`.
pub(crate) fn pip_and_fill(color: Option<Color>) -> (String, String) {
    match color {
        Some(color) => (
            color.to_short_name().to_lowercase(),
            format!("var({})", mana_var(color)),
        ),
        None => ("c".to_owned(), COLORLESS_FILL.to_owned()),
    }
}
