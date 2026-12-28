//! How long the screens wait, and how much they ask for, as the app does
//! it. Animation timings stay in each client; these change what a screen
//! does, not how it moves.

use std::time::Duration;

use crate::stack;

/// The wait after the last keystroke before a command-zone search runs on
/// Create and Edit.
pub const COMMAND_ZONE_SEARCH_DEBOUNCE: Duration = Duration::from_millis(800);

/// The wait after the last keystroke before a quick add search runs, on the
/// deck cards view and the commander maybeboard.
pub const QUICK_ADD_DEBOUNCE: Duration = Duration::from_millis(300);

/// How long Home's card search waits after a keystroke before it looks up: the 250 ms the
/// server's lookup limiter is sized for (four lookups a second at most).
pub const CARD_SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);

/// How long Home's card search waits after a 429 whose `Retry-After` it can't read: two of the
/// lookup limiter's one-a-second refills.
pub const CARD_SEARCH_RATE_LIMIT_WAIT: Duration = Duration::from_secs(2);

/// Characters a quick add search needs before it runs.
pub const QUICK_ADD_MIN_CHARS: usize = 2;

/// Whether `query`, trimmed, has the [`QUICK_ADD_MIN_CHARS`] characters a quick add search needs.
#[must_use]
pub fn quick_add_searches(query: &str) -> bool {
    query.trim().chars().count() >= QUICK_ADD_MIN_CHARS
}

/// Cards the deck cards view's quick add offers at most.
pub const QUICK_ADD_LIMIT: u32 = 5;

/// Commanders the commander maybeboard's quick add offers at most.
pub const MAYBEBOARD_QUICK_ADD_LIMIT: u32 = 8;

/// How long quantity taps on one card gather before they are sent as one
/// change.
pub const QUANTITY_FLUSH: Duration = Duration::from_millis(300);

/// How long Swipe select's maybeboard toast stays up, shorter than any band
/// so a run of up swipes doesn't stack them.
pub const MAYBEBOARD_TOAST: Duration = Duration::from_millis(1500);

/// The wait before the verification email can be sent again.
pub const RESEND_COOLDOWN: Duration = Duration::from_secs(60);

/// The countdown before Delete account goes through.
pub const DELETE_COUNTDOWN: Duration = Duration::from_secs(5);

/// How often the session upkeep runs: token refresh, the version gate and
/// the flavor card.
pub const UPKEEP_INTERVAL: Duration = Duration::from_secs(60);

/// The longest Home stays hidden while the replies that place its parts are out. Past it the
/// page shows in its loading shapes, and a late reply may still move them.
pub const HOME_HOLD: Duration = Duration::from_secs(5);

/// How long home's counters stay fresh before a return to home fetches
/// them again.
pub const COUNTS_FRESH: Duration = Duration::from_secs(60);

/// How old a copy of everybody's counters may be and still read `Live`; an
/// older one, as an edge cache serves, reads "as of" its day.
pub const COUNTS_LIVE: Duration = Duration::from_mins(5);

/// How long Activity's heatmap keeps a picked day's readout before letting
/// it go: orangui's heat pick, [`orangui_core::heat::PICK_MS`], so every
/// client releases the pick at the same moment.
#[expect(
    clippy::as_conversions,
    reason = "u32 to u64 is lossless, and u64::from is not callable in a const"
)]
pub const HEAT_PICK: Duration = Duration::from_millis(orangui_core::heat::PICK_MS as u64);

/// Cards one page of a card search or a swipe deck asks for.
pub const PAGE_SIZE: u32 = 25;

/// Cards left in a stack when the next page is fetched.
pub const LOAD_MORE_AT: usize = 5;

/// Most oracle tags the dictionary's search lists.
pub const DICTIONARY_RESULT_CAP: usize = 100;

/// Most oracle tags the deck form's oracle tag picker lists for a search.
pub const ORACLE_TAG_PICKER_LIMIT: usize = 40;

/// Most example cards Oracle tag examples holds: the swipe stack's own cap,
/// [`stack::MAX_CARDS_IN_STACK`], as the app's examples screen uses it.
pub const EXAMPLES_MAX_CARDS: usize = stack::MAX_CARDS_IN_STACK;

/// How long a newly dealt pile waits behind the ghost for its top card's image before it shows anyway.
pub const PILE_REVEAL_FALLBACK: Duration = Duration::from_millis(1500);

/// How long a swipe stack keeps its ghost under a top card whose image has
/// just loaded and decoded, so a phone's browser has painted it before the
/// cards under it may show.
pub const TOP_PAINT_GRACE: Duration = Duration::from_millis(400);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heat_pick_is_orangui_s() {
        assert_eq!(
            HEAT_PICK,
            Duration::from_millis(u64::from(orangui_core::heat::PICK_MS))
        );
        assert_eq!(HEAT_PICK, Duration::from_secs(4), "the app's 4 s pick");
    }
}
