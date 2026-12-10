//! The hold on a destructive confirmation: its confirm button stays disabled for a few seconds after the dialog opens and counts them down in its label, so a second tap landing where the first one did never confirms it.
//!
//! Clear maybeboard and Delete deck hold. Delete account counts its own, longer [`crate::timing::DELETE_COUNTDOWN`].

/// The seconds a held confirm button stays disabled after its dialog opens.
pub const SECS: u8 = 3;

/// A held confirm button's text with `seconds_left` on its hold: `text` and the count in parentheses while it counts, `text` alone once it can be pressed.
#[must_use]
pub fn label(text: &str, seconds_left: u8) -> String {
    match seconds_left {
        0 => text.to_owned(),
        left => format!("{text} ({left})"),
    }
}

/// Whether a confirm button with `seconds_left` on its hold is still disabled.
#[must_use]
pub const fn is_held(seconds_left: u8) -> bool {
    seconds_left > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_counts_down_then_reads_plain() {
        let labels: Vec<String> = (0..=SECS)
            .rev()
            .map(|left| label("Clear maybeboard", left))
            .collect();
        assert_eq!(
            labels,
            [
                "Clear maybeboard (3)",
                "Clear maybeboard (2)",
                "Clear maybeboard (1)",
                "Clear maybeboard",
            ]
        );
        assert_eq!(label("Delete", 1), "Delete (1)");
    }

    #[test]
    fn the_button_is_held_until_the_count_runs_out() {
        for left in 1..=SECS {
            assert!(is_held(left), "{left} left");
        }
        assert!(!is_held(0));
    }
}
