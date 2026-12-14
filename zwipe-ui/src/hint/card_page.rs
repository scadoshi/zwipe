//! The hint a card's page opens on `?`: the eye shows the card's details, and what the dock's
//! other buttons do.

use super::{HintContent, KeyIcon, icon_key, line, text};

/// The card page's title in its hint.
pub const TITLE: &str = "Card";

/// The card page's hint, naming the dock's buttons as they show: the eye, where the details
/// aren't already beside the card (`eye`), shows them with the card's printings and stats; Send
/// to puts it in a deck where a session can (`signed_in`), Create account standing in its place
/// signed out; and Share copies its link.
#[must_use]
pub fn content(signed_in: bool, eye: bool) -> HintContent {
    let send = if signed_in {
        line(vec![
            icon_key(KeyIcon::Send),
            text(" puts it in one of your decks."),
        ])
    } else {
        line(vec![
            icon_key(KeyIcon::UserPlus),
            text(" makes an account, so you can put it in your decks."),
        ])
    };
    let eye = eye.then(|| {
        line(vec![
            icon_key(KeyIcon::Eye),
            text(" shows its details, with its printings and stats."),
        ])
    });
    let blocks = [
        eye,
        Some(send),
        Some(line(vec![
            icon_key(KeyIcon::Share),
            text(" copies its link."),
        ])),
    ]
    .into_iter()
    .flatten()
    .collect();
    HintContent {
        title: TITLE.to_owned(),
        blocks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_names_the_eye_and_the_dock_by_their_icons() {
        let hint = content(true, /* eye */ true);
        assert_eq!(hint.title, "Card");
        assert_eq!(
            hint.plain(),
            "eye shows its details, with its printings and stats.\nsend puts it in one of your decks.\nshare copies its link."
        );
    }

    #[test]
    fn signed_out_create_account_stands_in_for_send_to() {
        let hint = content(false, /* eye */ true);
        assert_eq!(
            hint.plain(),
            "eye shows its details, with its printings and stats.\nuser-plus makes an account, so you can put it in your decks.\nshare copies its link."
        );
    }

    #[test]
    fn with_the_details_beside_the_card_there_is_no_eye() {
        let hint = content(true, /* eye */ false);
        assert_eq!(
            hint.plain(),
            "send puts it in one of your decks.\nshare copies its link."
        );
    }
}
