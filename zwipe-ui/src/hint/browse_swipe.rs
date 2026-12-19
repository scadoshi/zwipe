//! The hint a browse pile's swipe mode opens on `?`: a set's cards or the search results, one card
//! at a time, and the dock keys that move through them.

use super::one_time::DeckLayout;
use super::{HintContent, KeyIcon, Role, bullet, emph, icon_key, text};

/// The swipe mode's hint under `title`, the page's own. The eye is named only where the dock has
/// one (`layout` narrow; wide shows the details beside the card), and Send to only while `send` is
/// offered (signed in).
#[must_use]
pub fn content(title: &str, layout: DeckLayout, send: bool) -> HintContent {
    let mut blocks = vec![
        bullet(vec![
            text("Swipe "),
            emph("left", Role::Plain),
            text(" or "),
            icon_key(KeyIcon::ArrowLeft),
            text(" goes to the next card"),
        ]),
        bullet(vec![
            text("Swipe "),
            emph("down", Role::Plain),
            text(" or "),
            icon_key(KeyIcon::ArrowDown),
            text(" goes back one"),
        ]),
    ];
    if send {
        blocks.push(bullet(vec![
            icon_key(KeyIcon::Send),
            text(" sends the card to a deck"),
        ]));
    }
    if layout == DeckLayout::Narrow {
        blocks.push(bullet(vec![
            icon_key(KeyIcon::Eye),
            text(" shows the card's details"),
        ]));
    }
    HintContent {
        title: title.to_owned(),
        blocks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_names_each_swipe_and_every_dock_key() {
        let hint = content("Set", DeckLayout::Narrow, true);
        assert_eq!(hint.title, "Set");
        assert_eq!(
            hint.plain(),
            "Swipe left or arrow-left goes to the next card\nSwipe down or arrow-down goes back one\nsend sends the card to a deck\neye shows the card's details"
        );
    }

    #[test]
    fn the_hint_leaves_out_the_keys_the_dock_lacks() {
        let wide = content("Search", DeckLayout::Wide, false);
        assert_eq!(
            wide.plain(),
            "Swipe left or arrow-left goes to the next card\nSwipe down or arrow-down goes back one"
        );
    }
}
