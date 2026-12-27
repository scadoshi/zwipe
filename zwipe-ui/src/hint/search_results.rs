//! The hint the card search's results page opens on `?`: where a card leads.

use super::{HintContent, KeyIcon, icon_key, line, text};

/// The results page's title in its hint.
pub const TITLE: &str = "Search";

/// The results page's hint: a card opens the results' swipe mode on it.
#[must_use]
pub fn content() -> HintContent {
    HintContent {
        title: TITLE.to_owned(),
        blocks: vec![
            line(vec![text("Select a card to swipe on from it.")]),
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
    fn the_hint_says_what_the_page_lists_and_where_a_card_leads() {
        let hint = content();
        assert_eq!(hint.title, "Search");
        assert_eq!(
            hint.plain(),
            "Every card that matches your search.\nSelect one to swipe through the results from it, with its details and stats.\narrow-left goes to the next card, arrow-down back one."
        );
    }
}
