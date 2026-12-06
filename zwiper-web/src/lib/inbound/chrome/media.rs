//! Whether the window is at least a width, for the few places where a wide
//! window changes what a screen does and not only how it looks.

pub use components::{
    COMPUTER_QUERY, KIT_MODAL_PX, STATS_COLUMN_PX, WIDE_PX, use_computer, use_min_width, use_wide,
};

/// The widest window whose header folds behind the hamburger. The full bar
/// signed in, with the Sets pill and a screen's `?`, needs about 1215px on one
/// row; the fold leaves room past that for a classic 15px scrollbar, so the
/// bar never wraps or clips above it.
pub const NAV_FOLD_MAX_PX: u32 = 1239;

/// The narrowest window with the full header, one past [`NAV_FOLD_MAX_PX`]: from here up a swipe
/// screen shows its title, on the line over its card.
pub const FULL_NAV_PX: u32 = 1240;

/// The kit's nav fold rules under [`NAV_FOLD_MAX_PX`], mounted after its own
/// sheet so the header folds up to that width and not only to 60rem.
pub fn nav_fold_css() -> String {
    format!(
        "@media (max-width: {NAV_FOLD_MAX_PX}px) {{\n{}}}",
        components::NAV_FOLD_CSS
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_full_header_starts_one_past_the_fold() {
        assert_eq!(Some(FULL_NAV_PX), NAV_FOLD_MAX_PX.checked_add(1));
    }

    #[test]
    fn a_computer_is_a_hovering_precise_pointer_on_the_wide_layout() {
        assert_eq!(
            COMPUTER_QUERY,
            format!("(hover: hover) and (pointer: fine) and (min-width: {WIDE_PX}px)")
        );
    }

    #[test]
    fn the_kit_s_nav_fold_rules_hold_up_to_the_fold() {
        let css = nav_fold_css();
        assert!(css.starts_with("@media (max-width: 1239px) {"), "{css}");
        assert!(css.contains(components::NAV_FOLD_CSS), "{css}");
    }
}
