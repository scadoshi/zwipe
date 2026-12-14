//! The hint the card search's results page opens on `?`: what the page lists and where a card
//! leads.

use super::{HintContent, KeyIcon, icon_key, line, text};

/// The results page's title in its hint.
pub const TITLE: &str = "Search results";

/// The results page's hint: every card the search matches, each opening its own page.
#[must_use]
pub fn content() -> HintContent {
    HintContent {
        title: TITLE.to_owned(),
        blocks: vec![
            line(vec![text("Every card that matches your search.")]),
            line(vec![text(
                "Select one to swipe through the results from it, with its details and stats.",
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
    fn the_hint_says_what_the_page_lists_and_where_a_card_leads() {
        let hint = content();
        assert_eq!(hint.title, "Search results");
        assert_eq!(
            hint.plain(),
            "Every card that matches your search.\nSelect one to swipe through the results from it, with its details and stats.\narrow-left goes to the next card, arrow-down back one."
        );
    }
}
