//! The swipe screens' last confirmation: `Last` and the last swipe's short word.

use dioxus::prelude::*;
use zwipe_ui::confirm::{LAST, WORD_WIDTH, WordTone};

/// The last confirmation: a `Last` label chip, as From labels the source chip, then the word the
/// last swipe `said` in the source chip's style. It takes no click and shows nothing until a
/// swipe says something, nor while `at_end`: the pile has run out, and the end's own line
/// replaces the last swipe's, so the chips would only repeat the swipe before it. Its place is
/// held either way, at the widest word's width ([`WORD_WIDTH`]).
///
/// `said` carries a count that changes on every confirmation, so the same word said twice eases
/// in again.
#[component]
pub fn ConfirmWords(said: Option<(u32, String)>, #[props(default)] at_end: bool) -> Element {
    let width = format!("min-width: {WORD_WIDTH}ch; box-sizing: content-box; text-align: center;");
    rsx! {
        if let (false, Some((count, text))) = (at_end, said) {
            span { class: "swipe-confirm-pair",
                span { class: "chip-row-label", "{LAST}" }
                // Each confirmation mounts a new word, so its fade plays again.
                crate::Remount { id: "{count}",
                    span {
                        class: "chip swipe-confirm-word {WordTone::of(&text).class()}",
                        style: "{width}",
                        "{text}"
                    }
                }
            }
        } else {
            // Nothing to say yet: the pair holds its place unseen, so the first word lands
            // without moving the row.
            span { class: "swipe-confirm-pair swipe-confirm-held", "aria-hidden": "true",
                span { class: "chip-row-label", "{LAST}" }
                span { class: "chip swipe-confirm-word swipe-word-plain", style: "{width}", "\u{a0}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pair for `said`, at the end or not.
    fn rendered(said: Option<(u32, String)>, at_end: bool) -> String {
        dioxus_ssr::render_element(rsx! {
            ConfirmWords { said, at_end }
        })
    }

    #[test]
    fn the_last_word_shows_after_last() {
        let html = rendered(Some((1, "Added".to_owned())), false);
        assert!(html.contains("Added") && html.contains(LAST), "{html}");
        assert!(!html.contains("swipe-confirm-held"), "{html}");
    }

    /// The pair holds the widest word's place before the first swipe and with any word after it,
    /// so no word moves the From row's wrap or the card under it.
    #[test]
    fn the_pair_holds_its_place_whatever_it_says() {
        let width = format!("min-width: {WORD_WIDTH}ch; box-sizing: content-box;");
        for said in [
            None,
            Some((0, "Kept".to_owned())),
            Some((1, "Removed".to_owned())),
        ] {
            let html = rendered(said, false);
            assert!(html.contains(&width), "{html}");
        }
    }

    #[test]
    fn nothing_said_or_the_end_holds_the_place_unseen() {
        for (said, at_end) in [(None, false), (Some((1, "Added".to_owned())), true)] {
            let html = rendered(said, at_end);
            assert!(html.contains("swipe-confirm-held"), "{html}");
            assert!(!html.contains("Added"), "{html}");
        }
    }
}
