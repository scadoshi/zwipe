//! The hint a set's page opens on `?`: what the page lists and how its swipe mode moves.

use super::{HintContent, KeyIcon, icon_key, line, text};

/// The set page's title in its hint.
pub const TITLE: &str = "Set";

/// The set page's hint: the set's cards in order, each opening the set's swipe mode on it.
#[must_use]
pub fn content() -> HintContent {
    HintContent {
        title: TITLE.to_owned(),
        blocks: vec![
            line(vec![text(
                "Every card in the set, in collector number order.",
            )]),
            line(vec![text(
                "Select one to swipe through the set from it, with its details and stats.",
            )]),
            line(vec![
                icon_key(KeyIcon::ArrowLeft),
                text(" goes to the next card, "),
                icon_key(KeyIcon::ArrowDown),
                text(" back one."),
            ]),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_says_what_the_page_lists_and_how_its_swipe_moves() {
        let hint = content();
        assert_eq!(hint.title, "Set");
        assert_eq!(
            hint.plain(),
            "Every card in the set, in collector number order.\nSelect one to swipe through the set from it, with its details and stats.\narrow-left goes to the next card, arrow-down back one."
        );
    }
}
