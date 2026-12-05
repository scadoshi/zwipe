//! The check every Create deck action runs before it opens the create screen.

use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::commander_eligibility::is_valid_commander;
use zwipe_core::domain::deck::{Format, UNVERIFIED_MAX_DECKS_PER_USER};

use crate::toast::{LONG, Toast, ToastKind};

/// The warning an unverified account sees once it holds as many decks as it may.
pub const VERIFY_TO_CREATE: &str = "Verify your email to create more than one deck";

/// Whether the user may start a new deck, given whether their email is verified and how many decks they hold now.
///
/// A verified account always passes: its cap is the server's to report. The count is the client's loaded deck list, so a list that hasn't loaded counts as 0 and passes, and the server still refuses an over-cap create.
///
/// # Errors
///
/// An unverified account holding [`UNVERIFIED_MAX_DECKS_PER_USER`] decks or more gets the [`VERIFY_TO_CREATE`] warning, up for [`LONG`], a block that carries over to the next screen.
pub fn create_gate(verified: bool, deck_count: usize) -> Result<(), Toast> {
    let at_limit = i64::try_from(deck_count).map_or(true, |n| n >= UNVERIFIED_MAX_DECKS_PER_USER);
    if verified || !at_limit {
        return Ok(());
    }
    Err(Toast::new(ToastKind::Warning, VERIFY_TO_CREATE, LONG).carried())
}

/// Whether `card` can lead a Commander deck, which a Create deck from a card offers only then.
#[must_use]
pub fn can_lead(card: &Card) -> bool {
    is_valid_commander(card, &Format::Commander)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verified_account_always_passes() {
        for count in [0, 1, 2, 20, usize::MAX] {
            assert_eq!(create_gate(true, count), Ok(()), "count {count}");
        }
    }

    #[test]
    fn an_unverified_account_with_no_deck_passes() {
        assert_eq!(create_gate(false, 0), Ok(()));
    }

    #[test]
    fn an_unverified_account_at_or_over_the_cap_is_warned() {
        let warning = Toast::new(ToastKind::Warning, VERIFY_TO_CREATE, LONG).carried();
        for count in [1, 2, 20, usize::MAX] {
            assert_eq!(
                create_gate(false, count),
                Err(warning.clone()),
                "count {count}"
            );
        }
    }

    #[test]
    fn the_warning_matches_the_app() {
        let Err(toast) = create_gate(false, 1) else {
            panic!("an unverified account with a deck is gated");
        };
        assert_eq!(toast.kind, ToastKind::Warning);
        assert_eq!(toast.text, "Verify your email to create more than one deck");
        assert_eq!(toast.duration, LONG);
    }

    #[test]
    fn the_warning_names_the_cap() {
        assert_eq!(
            UNVERIFIED_MAX_DECKS_PER_USER, 1,
            "{VERIFY_TO_CREATE:?} spells the cap out as one deck"
        );
        assert!(VERIFY_TO_CREATE.contains("more than one deck"));
    }
}
