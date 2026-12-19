//! The hint the guides index opens on `?`: what the guides are and how to open one.

use super::{HintContent, bullet, text};

/// The guides index's title in its hint.
pub const TITLE: &str = "Guides";

/// The guides index's hint: one guide to each part of zwipe, each opened from its box.
#[must_use]
pub fn content() -> HintContent {
    HintContent {
        title: TITLE.to_owned(),
        blocks: vec![
            bullet(vec![text(
                "How each part of Zwipe works, one guide to a topic",
            )]),
            bullet(vec![text("Pick a guide to read it")]),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_says_what_the_guides_are_and_how_to_open_one() {
        let hint = content();
        assert_eq!(hint.title, "Guides");
        assert_eq!(
            hint.plain(),
            "How each part of Zwipe works, one guide to a topic\nPick a guide to read it"
        );
    }
}
