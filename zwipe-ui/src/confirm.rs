//! The short word for a swipe's confirmation. The swipe screens name each
//! confirmation in full ("Added to deck"); the quiet chip and the toast both
//! say the short form ("Added"), so a stack of them stays close in width.

use crate::screens::{add_cards, deck_cards, remove_cards, swipe_select};

/// The label before the chip's word, as From is before the source chip.
pub const LAST: &str = "Last";

/// The widest chip word, in characters ("Removed", "Skipped"). The chip holds this width
/// whatever word it shows, and holds its place before the first swipe, so a word of another
/// length never moves the row or the card under it.
pub const WORD_WIDTH: usize = 7;

/// The chip's word for a confirmation that says `text` in full. A text this
/// table does not know shows as it is.
#[must_use]
pub fn chip_word(text: &str) -> &str {
    match text {
        add_cards::SKIPPED => "Skipped",
        add_cards::ADDED_TO_DECK => "Added",
        // `swipe_select::SAVED` reads the same as `ADDED_TO_MAYBEBOARD`.
        add_cards::ADDED_TO_MAYBEBOARD | remove_cards::MOVED_TO_MAYBEBOARD => "Maybe",
        remove_cards::KEPT => "Kept",
        remove_cards::REMOVED => "Removed",
        deck_cards::MOVED_TO_MAINBOARD => "Main",
        add_cards::UNDID_SKIP
        | add_cards::UNDID_ADD
        | add_cards::UNDID_MAYBEBOARD
        | add_cards::UNDID_MOVE_TO_MAINBOARD
        | remove_cards::UNDID_KEEP
        | remove_cards::UNDID_REMOVE
        | remove_cards::UNDID_MOVE
        | swipe_select::UNSAVED => "Undid",
        picked if picked.ends_with(" selected") => "Picked",
        other => other,
    }
}

/// What a confirmation's word says the swipe did, which colors its chip as the dock colors
/// the swipe: an add or pick green, a remove red, a set-aside blue, a skip, keep or undo plain,
/// and a swipe that failed in the error color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WordTone {
    /// Added, moved to the main deck, picked.
    Add,
    /// Removed.
    Remove,
    /// Set aside to the maybeboard.
    Maybe,
    /// Skipped, kept, undone, or a word this table does not know.
    Plain,
    /// The swipe did not go through.
    Failed,
}

impl WordTone {
    /// The tone of the chip word `word`, as [`chip_word`] gives it.
    #[must_use]
    pub fn of(word: &str) -> Self {
        match word {
            "Added" | "Main" | "Picked" => Self::Add,
            "Removed" => Self::Remove,
            "Maybe" => Self::Maybe,
            add_cards::NOT_ADDED
            | add_cards::NOT_SKIPPED
            | remove_cards::NOT_MOVED
            | remove_cards::NOT_REMOVED
            | swipe_select::NOT_SAVED => Self::Failed,
            _ => Self::Plain,
        }
    }

    /// The class the chip takes for this tone.
    #[must_use]
    pub fn class(self) -> &'static str {
        match self {
            Self::Add => "swipe-word-add",
            Self::Remove => "swipe-word-remove",
            Self::Maybe => "swipe-word-maybe",
            Self::Plain => "swipe-word-plain",
            Self::Failed => "swipe-word-failed",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toast::{Toast, ToastKind};

    #[test]
    fn each_word_takes_the_color_of_what_its_swipe_did() {
        for (word, tone) in [
            ("Added", WordTone::Add),
            ("Picked", WordTone::Add),
            ("Removed", WordTone::Remove),
            ("Maybe", WordTone::Maybe),
            ("Skipped", WordTone::Plain),
            ("Undid", WordTone::Plain),
            (add_cards::NOT_ADDED, WordTone::Failed),
            (add_cards::NOT_SKIPPED, WordTone::Failed),
            (remove_cards::NOT_MOVED, WordTone::Failed),
            (remove_cards::NOT_REMOVED, WordTone::Failed),
        ] {
            assert_eq!(WordTone::of(word), tone, "{word}");
        }
    }

    #[test]
    fn each_confirmation_has_its_short_word() {
        for (text, word) in [
            (add_cards::SKIPPED, "Skipped"),
            (add_cards::ADDED_TO_DECK, "Added"),
            (add_cards::ADDED_TO_MAYBEBOARD, "Maybe"),
            (add_cards::UNDID_SKIP, "Undid"),
            (add_cards::UNDID_ADD, "Undid"),
            (add_cards::UNDID_MAYBEBOARD, "Undid"),
            (add_cards::UNDID_MOVE_TO_MAINBOARD, "Undid"),
            (remove_cards::KEPT, "Kept"),
            (remove_cards::REMOVED, "Removed"),
            (remove_cards::MOVED_TO_MAYBEBOARD, "Maybe"),
            (deck_cards::MOVED_TO_MAINBOARD, "Main"),
            (remove_cards::UNDID_KEEP, "Undid"),
            (remove_cards::UNDID_REMOVE, "Undid"),
            (remove_cards::UNDID_MOVE, "Undid"),
            (swipe_select::SAVED, "Maybe"),
            (swipe_select::UNSAVED, "Undid"),
            ("Commander selected", "Picked"),
        ] {
            assert_eq!(chip_word(text), word, "{text}");
        }
    }

    #[test]
    fn the_chip_holds_the_widest_word() {
        let words = [
            "Skipped",
            "Added",
            "Maybe",
            "Undid",
            "Kept",
            "Removed",
            "Main",
            "Picked",
            add_cards::MOVED_TO_MAINBOARD_CHIP,
        ];
        let widest = words.iter().map(|w| w.chars().count()).max();
        assert_eq!(widest, Some(WORD_WIDTH));
        for (text, word) in [
            (add_cards::SKIPPED, "Skipped"),
            (remove_cards::REMOVED, "Removed"),
            (remove_cards::KEPT, "Kept"),
        ] {
            assert!(chip_word(text).chars().count() <= WORD_WIDTH, "{word}");
        }
    }

    #[test]
    fn add_keeps_its_own_word_for_a_move_to_mainboard() {
        let toast = Toast::quick(ToastKind::Success, add_cards::MOVED_TO_MAINBOARD)
            .with_chip(add_cards::MOVED_TO_MAINBOARD_CHIP);
        assert_eq!(toast.chip_word(), "Added");
        let remove = Toast::quick(ToastKind::Success, remove_cards::MOVED_TO_MAINBOARD);
        assert_eq!(remove.chip_word(), "Main");
    }

    #[test]
    fn an_unknown_confirmation_shows_as_it_is() {
        assert_eq!(chip_word("Something new"), "Something new");
    }
}
