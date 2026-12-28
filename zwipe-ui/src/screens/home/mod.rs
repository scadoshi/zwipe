//! Home: one header line holding the title, the counts under their Activity heading with its You | All scope and the Playstyle colors bar, then the hand of cards, Recent decks beside Explore, the week chart, the greeting and the first-login hint.
//!
//! Home's data outlives a visit: the client keeps the counters, the playstyle summary, the featured card, the decks, the hand's cards and the scope above its screens, so a return to Home draws them at once. The client hands what it holds to [`Action::Load`] as [`Cached`], the model asks for what is missing or old, and the client writes each reply to its own copy as well as handing it back. The figures come from [`crate::home`] and the colors bar's shares from [`crate::colors`].
//!
//! The hand is one card per area, each a link into it: the last deck touched (its commander), a suggested commander, the newest commander maybeboard entry, the card in the most of the user's decks, the featured card, a card from the newest set and the deck card added last. A card whose data the user has none of is left out.

#[cfg(test)]
mod tests;

mod deck_shape;
mod kept_week;

use std::cmp::{Ordering, Reverse};

use chrono::{DateTime, Datelike, Days, NaiveDate, TimeDelta, Utc};
use uuid::Uuid;
use zwipe_core::content::guides::GUIDES;
use zwipe_core::domain::card::scryfall_data::ImageSize;
use zwipe_core::domain::card::set_catalog::CatalogSet;
use zwipe_core::domain::card::{Card, slug};
use zwipe_core::domain::deck::deck_profile::DeckProfile;
use zwipe_core::domain::user::User;
use zwipe_core::domain::user::hints::OneTimeHint;
use zwipe_core::http::contracts::changelog::HttpChangelog;
use zwipe_core::http::contracts::suggestions::{
    HttpHome, HttpOutcomeDay, HttpPlayStyleSummary, HttpSwipeOutcomes,
};

pub use self::deck_shape::{DeckChip, DeckShape, deck_shapes_from_line, deck_shapes_line};
pub use self::kept_week::KeptWeek;
use crate::colors::{ColorCounts, Share};
use crate::generation::{Generation, Ticket};
use crate::home::{self, Figures, Scope, UserSource};
use crate::toast::Toast;

/// The screen's title.
pub const TITLE: &str = "Home";

/// The tag the counters elsewhere carry once they come from this launch.
pub const LIVE: &str = "Live";

/// Recent decks' heading.
pub const RECENT_DECKS: &str = "Recent decks";

/// Recent decks' button that opens Create deck.
pub const NEW_DECK: &str = "Create deck";

/// Recent decks' line while the user has no deck.
pub const NO_DECKS: &str = "No decks yet";

/// Recent decks' line when the decks failed to load and none are held.
pub const DECKS_FAILED: &str = "Couldn't load your decks";

/// How many decks Recent decks lists, the most recently changed first.
pub const LATEST_DECKS: usize = 3;

/// Explore's heading.
pub const EXPLORE: &str = "Explore";

/// The Explore entry's label over the day's guide.
pub const GUIDE: &str = "Guide";

/// The Explore entry's label over the newest release.
pub const WHATS_NEW: &str = "What's new";

/// The counts' heading, which opens Activity.
pub const ACTIVITY: &str = crate::screens::activity::TITLE;

/// The colors bar's heading, which opens Playstyle.
pub const PLAYSTYLE: &str = "Playstyle";

/// The colors bar's line before any deck has a card.
pub const NO_PLAY_STYLE: &str = "No playstyle yet";

/// The colors bar's line when the summary failed to load and none is held.
pub const PLAY_STYLE_FAILED: &str = "Couldn't load your playstyle";

/// The You | All pair's accessible name.
pub const WHOSE_COUNTS: &str = "Whose counts";

/// The hand's accessible name.
pub const HAND: &str = "Your hand";

/// The suggested commander's short label, on the card while it rests in the hand.
pub const COMMANDERS: &str = "Commanders";

/// The newest commander maybeboard entry's short label, on the card while it rests in the hand.
pub const MAYBEBOARD: &str = "Maybeboard";

/// The featured card's short label, on the card while it rests in the hand.
pub const FEATURED_SHORT: &str = "Featured";

/// The last deck's card's short label, on the card while it rests in the hand.
pub const DECK_SHORT: &str = "Deck";

/// The newest set's card's short label, on the card while it rests in the hand.
pub const SET_SHORT: &str = "Set";

/// The most used card's short label, on the card while it rests in the hand.
pub const MOST_USED_SHORT: &str = "Most used";

/// The last card added's short label, on the card while it rests in the hand.
pub const LAST_ADDED_SHORT: &str = "Last added";

/// What the last deck's card is, over it while it is lifted.
pub const LAST_DECK: &str = "Last deck modified";

/// What the suggested commander's card is, over it while it is lifted.
pub const SUGGESTED: &str = "Suggested commander";

/// What the newest commander maybeboard entry's card is, over it while it is lifted.
pub const LAST_MAYBE: &str = "Last commander added to maybeboard";

/// What the featured card is, over it while it is lifted.
pub const FEATURED: &str = "Featured card";

/// What the newest set's card is, over it while it is lifted.
pub const LATEST_SET: &str = "Latest set";

/// What the card in the most of the user's decks is, over it while it is lifted.
pub const MOST_USED: &str = "Your most used card";

/// What the deck card added most recently is, over it while it is lifted.
pub const LAST_ADDED: &str = "Last card added";

/// The button under a selected deck card (last deck modified, last card added).
pub const GO_DECK: &str = "Open deck";

/// The button under a selected suggested commander.
pub const GO_COMMANDERS: &str = "See commanders";

/// The button under a selected maybeboard card.
pub const GO_MAYBEBOARD: &str = "Open maybeboard";

/// The button under a selected most used card.
pub const GO_PLAYSTYLE: &str = "See playstyle";

/// The button under a selected featured card.
pub const GO_CARD: &str = "Card details";

/// The button under a selected latest set card.
pub const GO_SET: &str = "View set";

/// The most cards a row of the two-row hand holds. A hand of no more than this many stands there
/// as a single strip.
pub const TWO_ROW_LEN: usize = 4;

/// How many cards the two-row hand shows, at most [`TWO_ROW_LEN`] to a row: the first ones in the
/// hand's order. A hand of more than this many hides the rest in two rows.
pub const TWO_ROW_HAND: usize = 2 * TWO_ROW_LEN;

/// How many card shapes the hand ghosts while it loads: one per area.
pub const LOADING_PLACES: usize = 7;

/// The resting labels the card shapes stand for while the hand loads: a full hand's, in its order,
/// so the ghost takes the room and the layout a full hand does.
const GHOST_LABELS: [&str; LOADING_PLACES] = [
    DECK_SHORT,
    COMMANDERS,
    MAYBEBOARD,
    MOST_USED_SHORT,
    FEATURED_SHORT,
    SET_SHORT,
    LAST_ADDED_SHORT,
];

/// How far each card in a small hand turns from the one beside it, in degrees.
const FAN_STEP_DEG: f64 = 7.0;

/// How far a card in a small hand drops for each half step it sits from the hand's middle,
/// squared, in rem, so the cards follow an arc.
const FAN_DROP_REM: f64 = 0.16;

/// The most an outer card turns, in degrees, however many cards the hand holds.
const FAN_MAX_TURN_DEG: f64 = 12.0;

/// The most an outer card drops below the middle, in rem, however many cards the hand holds.
const FAN_MAX_DROP_REM: f64 = 2.0;

/// How a card's height stands to its width, at Scryfall's 488 by 680 image.
const CARD_RATIO: f64 = 680.0 / 488.0;

/// The widest a card in the one-row hand draws, in rem.
pub const ONE_ROW_MOST_REM: f64 = 15.0;

/// The widest a card in the two-row hand draws, in rem. A hand leaves one row only once its cards
/// there would be narrower than two rows draw them, so the cards never shrink on the switch.
pub const TWO_ROW_MOST_REM: f64 = 10.0;

/// The narrowest a card in the two-row hand draws while its rows' labels fit, in rem.
pub const TWO_ROW_LEAST_REM: f64 = 7.0;

/// How much of the two-row hand's width a card takes between [`TWO_ROW_LEAST_REM`] and
/// [`TWO_ROW_MOST_REM`].
pub const TWO_ROW_SHARE: f64 = 0.24;

/// The narrowest a card in the two-row hand ever draws, in rem. A row whose labels need more than
/// that leaves shortens its labels instead.
pub const TWO_ROW_FLOOR_REM: f64 = 5.5;

/// How far the two-row hand reaches past the one-row hand's box on each side, in rem: the page's
/// side padding.
pub const TWO_ROW_BLEED_REM: f64 = 1.0;

/// The most of a card a covered card's strip shows, in card widths, unless its label needs more.
pub const STRIP_MOST: f64 = 0.6;

/// The one-row hand's resting label chip, as the kit's `.stat-chip` draws it: its type size in
/// rem.
pub const CHIP_FONT_REM: f64 = 0.75;

/// How wide one label character is taken to be, in em: the default face is monospace at this
/// advance. The page measures the words it draws and widens a strip whose label runs longer.
pub const CHIP_CHAR_EM: f64 = 0.6;

/// The label chip's line height, in em.
pub const CHIP_LINE_EM: f64 = 1.4;

/// The label chip's padding on each side, in rem (`--control-pad-x-sm`, the kit's stat chip).
pub const CHIP_PAD_X_REM: f64 = 0.375;

/// The label chip's padding above and below, in rem (`--space-1`).
pub const CHIP_PAD_Y_REM: f64 = 0.25;

/// The label chip's border, in CSS pixels.
pub const CHIP_BORDER_PX: f64 = 1.0;

/// How far the label chip sits in from its card's left edge, in card widths (`3cqi`).
pub const CHIP_INSET: f64 = 0.03;

/// The clear room between a resting label chip and the next card in the one-row hand, in rem.
pub const STRIP_GAP_REM: f64 = 0.25;

/// How much of the [`fan_pose`] turn each row of the two-row hand keeps: a row of four turns its
/// outer cards 8.4 degrees, a row of three 5.6, a row of two 2.8, and every card in a row turns
/// 5.6 degrees past the one before it.
const TWO_ROW_TURN_SCALE: f64 = 0.8;

/// How much of the [`fan_pose`] drop each row of the two-row hand keeps: a row of four drops its
/// outer cards 0.432rem, a row of three 0.192rem, a row of two 0.048rem. Cards of the two-row size at those turns stand
/// on a circle that drops about that much, so the arc follows the turn.
const TWO_ROW_DROP_SCALE: f64 = 0.3;

/// The fewest cards a hand holds for its single strip to split into two balanced rows.
pub const SPLIT_LEAST: usize = 3;

/// The two-row hand's resting label chip: its type size in rem.
pub const TWO_ROW_CHIP_FONT_REM: f64 = 0.6875;

/// What a covered card's strip holds in the two-row hand besides its label's words: the chip's
/// inset and its padding on each side (`--space-1` each), its border and 3px of clear room before
/// the next card.
const TWO_ROW_STRIP_BASE: RemPx = RemPx { rem: 0.75, px: 5.0 };

/// How much of a card's height the two-row hand's second row reaches up over the top row. The top
/// cards keep their upper part showing, their labels, name lines and most of their art.
pub const TWO_ROW_TUCK: f64 = 0.4;

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Destination {
    /// This deck, from its row in Recent decks or the last deck's card.
    Deck(Uuid),
    /// Create deck, from Recent decks.
    CreateDeck,
    /// The suggested commanders, from the suggested commander's card.
    Commanders,
    /// The commander maybeboard, from its newest entry's card.
    CommanderMaybeboard,
    /// Playstyle, from the colors bar.
    Playstyle,
    /// Activity, from the counts' heading.
    Activity,
    /// A card's page, from the featured card.
    Card {
        /// The card's name as its page's path holds it.
        slug: String,
        /// The printing shown.
        id: Uuid,
    },
    /// A set's page, by its code, from the newest set's card.
    Set(String),
    /// The changelog, from Explore's What's new.
    Changelog,
    /// A guide, by its slug, from Explore.
    Guide(&'static str),
}

/// How old a client's copy of some counters is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Age {
    /// Saved by the last launch: shown and asked for again.
    Restored,
    /// Fetched this launch under [`COUNTS_FRESH`](crate::timing::COUNTS_FRESH) ago: not asked for again.
    Fresh,
    /// Fetched this launch longer ago: shown and asked for again.
    Stale,
}

/// Counters a client holds, with how old they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CachedFigures {
    /// The counters as figures.
    pub figures: Figures,
    /// How old they are.
    pub age: Age,
}

/// The featured card a client holds, with when the server picks the next one.
#[derive(Debug, Clone, PartialEq)]
pub struct FlavorCard {
    /// The hour's card.
    pub card: Card,
    /// The top of the UTC hour after it was fetched, when it goes stale.
    pub expires_at: DateTime<Utc>,
}

impl FlavorCard {
    /// `card` as fetched at `now`, expiring at the top of the next UTC hour, when the server picks again.
    #[must_use]
    pub fn fetched(card: Card, now: DateTime<Utc>) -> Self {
        Self {
            card,
            expires_at: home::next_hour(now),
        }
    }

    /// Whether the server has picked a new card by `now`.
    #[must_use]
    pub fn is_expired(&self, now: DateTime<Utc>) -> bool {
        now >= self.expires_at
    }
}

/// The last deck touched and its commander, the hand's first card.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckCommander {
    /// The deck the card opens.
    pub deck_id: Uuid,
    /// The deck's name, the card's label.
    pub deck_name: String,
    /// The deck's commander.
    pub card: Card,
}

/// The newest set and one of its cards, the hand's set card.
#[derive(Debug, Clone, PartialEq)]
pub struct SetCard {
    /// The set's code, for its page.
    pub code: String,
    /// The set's name, the card's label.
    pub name: String,
    /// The card shown.
    pub card: Card,
}

/// The card on the most of the user's decks' mainboards, the hand's most used card.
#[derive(Debug, Clone, PartialEq)]
pub struct MostUsed {
    /// The card shown.
    pub card: Card,
    /// Decks with the card on their mainboard.
    pub decks: u32,
    /// Decks with any mainboard card, never fewer than `decks`.
    pub of_decks: u32,
}

/// The deck card added most recently and its deck, the hand's last card.
#[derive(Debug, Clone, PartialEq)]
pub struct LastAdded {
    /// The deck the card opens.
    pub deck_id: Uuid,
    /// The deck's name.
    pub deck_name: String,
    /// The card shown.
    pub card: Card,
}

/// The days with a swipe outcome that the server sent, this calendar week's and the last's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Week {
    /// Today when the server answered, in the zone it was told: today on the chart.
    pub through: NaiveDate,
    /// The days with any outcome, oldest first. A day with none is absent.
    pub days: Vec<HttpOutcomeDay>,
}

/// What Home keeps for the next visit once the hand has settled: the hand's cards, each `None` when the user has none, and the week that arrived with them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HeldHand {
    /// The last deck touched and its commander.
    pub last_deck: Option<DeckCommander>,
    /// The top suggested commander.
    pub suggested: Option<Card>,
    /// The newest commander maybeboard entry.
    pub maybe: Option<Card>,
    /// A card from the newest set.
    pub newest_set: Option<SetCard>,
    /// The card in the most of the user's decks.
    pub most_used: Option<MostUsed>,
    /// The deck card added most recently.
    pub last_added: Option<LastAdded>,
    /// The week's swipe outcomes, `None` when none ever arrived.
    pub week: Option<Week>,
}

/// Whether the user has anything for a section to show.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Presence {
    /// The replies that tell are still out.
    Unknown,
    /// The user has nothing for it, so the section is left out.
    Nothing,
    /// The section is drawn, a load that failed included.
    #[default]
    Something,
}

/// The sections a new account has nothing for yet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Sections {
    /// The counts and This week, there once the user has ever created a deck, searched or swiped.
    pub activity: Presence,
    /// The Playstyle colors bar, there once a deck has cards.
    pub play_style: Presence,
}

impl Sections {
    /// Whether it is still unknown which sections are drawn, so nothing under them has its place yet.
    #[must_use]
    pub fn waiting(self) -> bool {
        self.activity == Presence::Unknown || self.play_style == Presence::Unknown
    }

    /// Whether the user has nothing for any of them: a new account's Home.
    #[must_use]
    pub fn none(self) -> bool {
        self.activity == Presence::Nothing && self.play_style == Presence::Nothing
    }
}

/// Which sections a user's Home last had, for a client to remember, so their next Home puts everything in its place at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeptSections {
    /// None: a new account's Home.
    None,
    /// The counts and This week, with no colors for the Playstyle bar.
    Activity,
    /// The counts, This week and the Playstyle colors bar.
    All,
}

impl KeptSections {
    /// These sections and the user they are for, as one line for a client's store.
    #[must_use]
    pub fn line(self, user: Uuid) -> String {
        let word = match self {
            Self::None => KEPT_NONE,
            Self::Activity => KEPT_ACTIVITY,
            Self::All => KEPT_ALL,
        };
        format!("{user}|{word}")
    }

    /// The sections a [`line`](Self::line) holds for `user`, or `None` when it is another user's or is not one.
    #[must_use]
    pub fn from_line(line: &str, user: Uuid) -> Option<Self> {
        let (owner, kept) = line.split_once('|')?;
        if owner != user.to_string() {
            return None;
        }
        match kept {
            KEPT_NONE => Some(Self::None),
            KEPT_ACTIVITY => Some(Self::Activity),
            KEPT_ALL => Some(Self::All),
            _ => None,
        }
    }
}

/// A [`KeptSections::line`]'s word for no section.
const KEPT_NONE: &str = "none";
/// A [`KeptSections::line`]'s word for every section.
const KEPT_ALL: &str = "all";
/// A [`KeptSections::line`]'s word for the counts and This week alone.
const KEPT_ACTIVITY: &str = "activity";

/// How many rows a user's Recent decks last stood, with the user they are for, as one line for a client's store.
#[must_use]
pub fn deck_rows_line(user: Uuid, rows: usize) -> String {
    format!("{user}|{rows}")
}

/// The rows a [`deck_rows_line`] holds for `user`, or `None` when it is another user's, is not one, or counts more than Recent decks draws.
#[must_use]
pub fn deck_rows_from_line(line: &str, user: Uuid) -> Option<usize> {
    let (owner, rows) = line.split_once('|')?;
    if owner != user.to_string() {
        return None;
    }
    rows.parse().ok().filter(|rows| *rows <= LATEST_DECKS)
}

/// What the client holds as Home opens, from its caches above the screens.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cached {
    /// The signed-in user's id. `None` fetches nothing that needs a session.
    pub user: Option<Uuid>,
    /// The scope the user last picked.
    pub scope: Scope,
    /// Everybody's counters, if any copy is held.
    pub everybody: Option<CachedFigures>,
    /// The signed-in user's own counters, if a copy of theirs is held. Another user's copy is left out.
    pub mine: Option<CachedFigures>,
    /// The signed-in user's playstyle summary, if a copy of theirs is held. Another user's copy is left out.
    pub play_style: Option<HttpPlayStyleSummary>,
    /// The featured card, if one is held, expired or not.
    pub flavor: Option<FlavorCard>,
    /// The signed-in user's decks, if a copy of theirs is held. Another user's copy is left out.
    pub decks: Option<Vec<DeckProfile>>,
    /// The signed-in user's hand from the last visit, if a copy of theirs is held. Another user's copy is left out.
    pub hand: Option<HeldHand>,
    /// The places of the hand this user was last dealt ([`Hand::label_chars`]), if the client remembers them, for the card shapes to stand for while the hand loads. Another user's are left out.
    pub places: Option<Vec<usize>>,
    /// The sections this user's Home last had ([`State::kept_sections`]), if the client remembers them. Another user's are left out.
    pub sections: Option<KeptSections>,
    /// How many rows this user's Recent decks last stood ([`State::kept_deck_rows`]), if the client remembers it, for as many ghosts while the decks load. Another user's is left out.
    pub deck_rows: Option<usize>,
    /// Whether the user swiped or searched since the session began, which their counters may not say yet.
    pub active: bool,
    /// The time Home opens, for the featured card's expiry.
    pub now: DateTime<Utc>,
}

/// What a user does on Home, and each reply the client hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Opens Home with what the client holds. Every fetch starts again, and replies to an earlier visit are dropped.
    Load(Box<Cached>),
    /// The user arrived for the fetch holding `ticket`. The client has already stored them in its session.
    UserLoaded {
        /// The ticket from the [`Effect::FetchUser`] this answers.
        ticket: Ticket,
        /// The user as the server has them now.
        user: Box<User>,
        /// Whether the client has said hello this launch.
        greeted: bool,
    },
    /// The user fetch holding `ticket` failed.
    UserFailed {
        /// The ticket from the [`Effect::FetchUser`] this answers.
        ticket: Ticket,
        /// The user the client's session holds, if any, to greet instead.
        cached: Option<Box<User>>,
        /// Whether the client has said hello this launch.
        greeted: bool,
    },
    /// Everybody's counters arrived for the fetch holding `ticket`.
    CountsLoaded {
        /// The ticket from the [`Effect::FetchCounts`] this answers.
        ticket: Ticket,
        /// Everybody's counters.
        figures: Figures,
    },
    /// Everybody's counters fetch holding `ticket` failed. Figures already held stay; with none, All says so with Retry.
    CountsFailed {
        /// The ticket from the [`Effect::FetchCounts`] this answers.
        ticket: Ticket,
    },
    /// The user's own counters arrived for the fetch holding `ticket`.
    MyCountsLoaded {
        /// The ticket from the [`Effect::FetchMyCounts`] this answers.
        ticket: Ticket,
        /// The user's own counters.
        figures: Figures,
    },
    /// The user's own counters fetch holding `ticket` failed. Figures already held stay; with none, You says so with Retry.
    MyCountsFailed {
        /// The ticket from the [`Effect::FetchMyCounts`] this answers.
        ticket: Ticket,
    },
    /// The playstyle summary arrived for the fetch holding `ticket`.
    PlayStyleLoaded {
        /// The ticket from the [`Effect::FetchPlayStyle`] this answers.
        ticket: Ticket,
        /// The summary.
        summary: HttpPlayStyleSummary,
    },
    /// The playstyle fetch holding `ticket` failed. A summary already held stays on screen.
    PlayStyleFailed {
        /// The ticket from the [`Effect::FetchPlayStyle`] this answers.
        ticket: Ticket,
    },
    /// The decks arrived for the fetch holding `ticket`.
    DecksLoaded {
        /// The ticket from the [`Effect::FetchDecks`] this answers.
        ticket: Ticket,
        /// Every deck of the user's.
        decks: Vec<DeckProfile>,
    },
    /// Another place read the deck list. It stands in for a fetch of Home's own that failed or is
    /// still out with none held, and is left alone otherwise.
    DecksListed {
        /// Every deck of the user's.
        decks: Vec<DeckProfile>,
    },
    /// The deck fetch holding `ticket` failed. Decks already held stay on screen.
    DecksFailed {
        /// The ticket from the [`Effect::FetchDecks`] this answers.
        ticket: Ticket,
    },
    /// Fetches the featured card again if it has expired by `now` and no fetch is out. The app and the web send it each time the session refreshes and once when the featured card's countdown reaches zero.
    CheckFlavor {
        /// The time now.
        now: DateTime<Utc>,
    },
    /// The featured card arrived for the fetch holding `ticket`. The client has already stored it.
    FlavorLoaded {
        /// The ticket from the [`Effect::FetchFlavor`] this answers.
        ticket: Ticket,
        /// The card with its expiry.
        flavor: Box<FlavorCard>,
    },
    /// The featured card fetch holding `ticket` failed. The card already held stays.
    FlavorFailed {
        /// The ticket from the [`Effect::FetchFlavor`] this answers.
        ticket: Ticket,
    },
    /// The last deck's commander arrived for the fetch holding `ticket`, `None` when the fetch failed.
    CommanderLoaded {
        /// The ticket from the [`Effect::FetchCommander`] this answers.
        ticket: Ticket,
        /// The commander.
        card: Option<Box<Card>>,
    },
    /// The suggested commanders arrived for the fetch holding `ticket`: the top one, `None` when the server has none to suggest.
    SuggestedLoaded {
        /// The ticket from the [`Effect::FetchSuggested`] this answers.
        ticket: Ticket,
        /// The top suggestion.
        card: Option<Box<Card>>,
    },
    /// The suggested commanders fetch holding `ticket` failed. The card is left out of the hand.
    SuggestedFailed {
        /// The ticket from the [`Effect::FetchSuggested`] this answers.
        ticket: Ticket,
    },
    /// The commander maybeboard arrived for the fetch holding `ticket`: its newest entry, `None` when it is empty.
    MaybeboardLoaded {
        /// The ticket from the [`Effect::FetchMaybeboard`] this answers.
        ticket: Ticket,
        /// The newest entry.
        card: Option<Box<Card>>,
    },
    /// The commander maybeboard fetch holding `ticket` failed. The card is left out of the hand.
    MaybeboardFailed {
        /// The ticket from the [`Effect::FetchMaybeboard`] this answers.
        ticket: Ticket,
    },
    /// The newest set's card arrived for the fetch holding `ticket`, `None` when the catalog has no such set or the set no card.
    NewestSetLoaded {
        /// The ticket from the [`Effect::FetchNewestSet`] this answers.
        ticket: Ticket,
        /// The set and its card.
        set: Option<Box<SetCard>>,
    },
    /// The set catalog or the newest set's card could not be fetched, for the fetch holding `ticket`. The card is left out of the hand.
    NewestSetFailed {
        /// The ticket from the [`Effect::FetchNewestSet`] this answers.
        ticket: Ticket,
    },
    /// Home's own data arrived for the fetch holding `ticket`: the week's outcomes, the most used card and the last card added.
    HomeLoaded {
        /// The ticket from the [`Effect::FetchHome`] this answers.
        ticket: Ticket,
        /// What the server answered.
        home: Box<HttpHome>,
    },
    /// The fetch of Home's own data holding `ticket` failed. A week and cards already held stay; with none held, the two cards are left out of the hand.
    HomeFailed {
        /// The ticket from the [`Effect::FetchHome`] this answers.
        ticket: Ticket,
    },
    /// Fetches the counters the scope shows again after a failed load, from the counts' Retry.
    RetryCounts,
    /// Fetches the decks again after a failed load, from Recent decks' Retry.
    RetryDecks,
    /// Fetches the playstyle summary again after a failed load, from the colors bar's Retry.
    RetryPlayStyle,
    /// Fetches Home's own data again after a failed load, from the week chart's Retry.
    RetryWeek,
    /// Shows this scope's counters. Picking the one showing does nothing.
    PickScope {
        /// The scope picked.
        scope: Scope,
        /// Whether the client holds the user's own counters from under [`COUNTS_FRESH`](crate::timing::COUNTS_FRESH) ago, so switching to them asks for none.
        mine_fresh: bool,
        /// Whether the client holds everybody's counters from under [`COUNTS_FRESH`](crate::timing::COUNTS_FRESH) ago, so switching back to them asks for none.
        everybody_fresh: bool,
    },
    /// Goes to a link's destination: a hand card, a deck row, an Explore entry or a button.
    Go(Destination),
}

/// What an action asks the client to do, in the order it should do it.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Fetches the user, stores them in the session, and answers with [`Action::UserLoaded`] or [`Action::UserFailed`] carrying this ticket.
    FetchUser(Ticket),
    /// Fetches the settings and applies the theme and pip style. Nothing answers; a failure only logs.
    FetchSettings,
    /// Fetches everybody's counters, stores them, and answers with [`Action::CountsLoaded`] or [`Action::CountsFailed`] carrying this ticket.
    FetchCounts(Ticket),
    /// Fetches the user's own counters, stores them, and answers with [`Action::MyCountsLoaded`] or [`Action::MyCountsFailed`] carrying this ticket.
    FetchMyCounts(Ticket),
    /// Fetches the playstyle summary, stores it, and answers with [`Action::PlayStyleLoaded`] or [`Action::PlayStyleFailed`] carrying this ticket.
    FetchPlayStyle(Ticket),
    /// Fetches the user's decks, stores them, and answers with [`Action::DecksLoaded`] or [`Action::DecksFailed`] carrying this ticket.
    FetchDecks(Ticket),
    /// Fetches the featured card, stores it, and answers with [`Action::FlavorLoaded`] or [`Action::FlavorFailed`] carrying this ticket.
    FetchFlavor(Ticket),
    /// Fetches the printing `card_id`, the last deck's commander, and answers with [`Action::CommanderLoaded`] carrying this ticket.
    FetchCommander {
        /// The ticket the answer carries.
        ticket: Ticket,
        /// The commander's printing.
        card_id: Uuid,
    },
    /// Fetches the commander suggestions, at most one, and answers with [`Action::SuggestedLoaded`] or [`Action::SuggestedFailed`] carrying this ticket.
    FetchSuggested(Ticket),
    /// Fetches the commander maybeboard and answers with [`Action::MaybeboardLoaded`] carrying this ticket and its first, newest, card, or with [`Action::MaybeboardFailed`].
    FetchMaybeboard(Ticket),
    /// Reads the set catalog, fetching it if the client holds none, picks the set with [`newest_set`], fetches its most played card and answers with [`Action::NewestSetLoaded`] carrying this ticket and the set with its card, or with [`Action::NewestSetFailed`] when either fetch failed.
    FetchNewestSet(Ticket),
    /// Fetches Home's own data and answers with [`Action::HomeLoaded`] or [`Action::HomeFailed`] carrying this ticket.
    FetchHome(Ticket),
    /// Keeps the hand for the next visit, once every card of it has settled.
    KeepHand(Box<HeldHand>),
    /// Opens this one-time hint if the user hasn't seen it, and records it as seen.
    OfferHint(OneTimeHint),
    /// Saves the scope for the next launch and for the client's copy.
    SaveScope(Scope),
    /// Sets the client's once-per-launch greeted flag.
    MarkGreeted,
    /// Goes to this screen.
    Navigate(Destination),
    /// Raises this toast.
    Toast(Toast),
}

/// What Recent decks draws.
#[derive(Debug, Clone, PartialEq)]
pub enum RecentDecks {
    /// The decks are out and none are held: the rows ghost.
    Loading,
    /// The fetch failed and none are held: [`DECKS_FAILED`] with Retry.
    Failed,
    /// The user has no deck: [`NO_DECKS`] beside Create deck.
    Empty,
    /// The [`LATEST_DECKS`] most recently changed decks, newest first, as the Decks list draws them.
    Loaded(Vec<DeckProfile>),
}

/// What the colors bar draws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayStyle {
    /// The summary is out and none is held: the bar ghosts.
    Loading,
    /// The fetch failed and none is held: [`PLAY_STYLE_FAILED`] with Retry.
    Failed,
    /// No deck has a colored or colorless card: [`NO_PLAY_STYLE`].
    Empty,
    /// One segment per color the decks hold, and the line naming the top two.
    Colors {
        /// The segments, WUBRG then colorless, each its share of the cards.
        shares: Vec<Share>,
        /// "Mostly white and green", `None` when every card is colorless.
        mostly: Option<String>,
    },
}

/// The area a hand card opens, which its label chip names.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Area {
    /// The last deck touched, with its name.
    LastDeck(String),
    /// The suggested commanders.
    Suggested,
    /// The commander maybeboard.
    Maybeboard,
    /// The featured card, with when the server picks the next one.
    Featured(DateTime<Utc>),
    /// The newest set, with its name.
    NewestSet(String),
    /// Playstyle, from the card in the most of the user's decks.
    MostUsed,
    /// The deck the last card was added to.
    LastAdded,
}

impl Area {
    /// What the card is, on its label chip while the card is lifted: "Last deck modified", "Featured card".
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::LastDeck(_) => LAST_DECK,
            Self::Suggested => SUGGESTED,
            Self::Maybeboard => LAST_MAYBE,
            Self::Featured(_) => FEATURED,
            Self::NewestSet(_) => LATEST_SET,
            Self::MostUsed => MOST_USED,
            Self::LastAdded => LAST_ADDED,
        }
    }

    /// The deck's or the set's name, for the areas that have one. A lifted card shows it on a chip of its own beside the label.
    #[must_use]
    pub fn subject(&self) -> Option<&str> {
        match self {
            Self::LastDeck(name) | Self::NewestSet(name) => Some(name),
            Self::Suggested
            | Self::Maybeboard
            | Self::Featured(_)
            | Self::MostUsed
            | Self::LastAdded => None,
        }
    }

    /// The words on the button under the card while it is selected, which goes where the card
    /// does: "Open deck", "See commanders".
    #[must_use]
    pub fn go_label(&self) -> &'static str {
        match self {
            Self::LastDeck(_) | Self::LastAdded => GO_DECK,
            Self::Suggested => GO_COMMANDERS,
            Self::Maybeboard => GO_MAYBEBOARD,
            Self::Featured(_) => GO_CARD,
            Self::NewestSet(_) => GO_SET,
            Self::MostUsed => GO_PLAYSTYLE,
        }
    }

    /// The one or two words naming the area on the card's label chip while the card rests in the hand.
    #[must_use]
    pub fn short_label(&self) -> &'static str {
        match self {
            Self::LastDeck(_) => DECK_SHORT,
            Self::Suggested => COMMANDERS,
            Self::Maybeboard => MAYBEBOARD,
            Self::Featured(_) => FEATURED_SHORT,
            Self::NewestSet(_) => SET_SHORT,
            Self::MostUsed => MOST_USED_SHORT,
            Self::LastAdded => LAST_ADDED_SHORT,
        }
    }
}

/// One card in the hand: a real card's image linking to its area.
#[derive(Debug, Clone, PartialEq)]
pub struct HandCard {
    /// The area it opens.
    pub area: Area,
    /// The card's name.
    pub name: String,
    /// The card's image at the normal size, `None` for a card with none.
    pub image: Option<String>,
    /// Where it goes.
    pub destination: Destination,
    /// The card itself, which an inspected card is drawn from and the card keys act on.
    pub card: Card,
}

impl HandCard {
    /// The card from `card` for `area`, going to `destination`.
    fn of(area: Area, card: &Card, destination: Destination) -> Self {
        let data = &card.scryfall_data;
        Self {
            area,
            name: data.name.clone(),
            image: data.primary_image_url(ImageSize::Normal).map(str::to_owned),
            destination,
            card: card.clone(),
        }
    }

    /// The link's accessible name, what the card is then its deck's or set's name, else the card's: "Suggested commander: Atraxa, Praetors' Voice", "Last deck modified: Elves".
    #[must_use]
    pub fn accessible_name(&self) -> String {
        let label = self.area.label();
        let subject = self.area.subject().unwrap_or(&self.name);
        format!("{label}: {subject}")
    }
}

/// One day of the week chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeekDay {
    /// The UTC date.
    pub day: NaiveDate,
    /// What the day's swipes came to, all zero for a day with none. `None` for a day still to come.
    pub outcomes: Option<HttpSwipeOutcomes>,
}

/// This week's swipe outcomes, Monday to Sunday, beside last week's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeekTotals {
    /// The seven days, Monday first.
    pub days: [WeekDay; 7],
    /// Every outcome of this week so far.
    pub this_week: u64,
    /// Every outcome of last week over the same days, Monday up to today's weekday.
    pub last_week: u64,
}

/// What the week chart draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::large_enum_variant,
    reason = "a short-lived Copy value built once per render and handed to the chart; boxing the week would cost an allocation to save a few hundred bytes of stack"
)]
pub enum WeekView {
    /// Nobody is signed in, so no week is asked for and the chart is not drawn.
    SignedOut,
    /// The week is out and none is held.
    Loading,
    /// The fetch failed and none is held.
    Failed,
    /// The week, held or fresh.
    Loaded(WeekTotals),
}

/// Every outcome of one day.
fn outcome_total(outcomes: HttpSwipeOutcomes) -> u64 {
    [outcomes.skipped, outcomes.maybed, outcomes.removed]
        .into_iter()
        .fold(outcomes.added, u64::saturating_add)
}

/// The Monday of `day`'s Monday-to-Sunday week.
fn monday_of(day: NaiveDate) -> NaiveDate {
    day.checked_sub_days(Days::new(u64::from(day.weekday().num_days_from_monday())))
        .unwrap_or(day)
}

impl Week {
    /// Whether the week holding `through` ended before the week holding `today` began.
    fn ended_before(&self, today: NaiveDate) -> bool {
        monday_of(self.through) < monday_of(today)
    }

    /// The week holding `through`, Monday to Sunday, with last week's total over the same days.
    fn totals(&self) -> WeekTotals {
        let through = self.through;
        let monday = monday_of(through);
        let last_monday = monday.checked_sub_days(Days::new(7)).unwrap_or(monday);
        let last_through = through.checked_sub_days(Days::new(7)).unwrap_or(through);
        let on = |day: NaiveDate| {
            self.days
                .iter()
                .find(|held| held.day == day)
                .map(|held| held.outcomes)
        };
        let mut next = Some(monday);
        let days = [(); 7].map(|()| {
            let day = next.unwrap_or(NaiveDate::MAX);
            next = day.succ_opt();
            WeekDay {
                day,
                outcomes: (day <= through).then(|| on(day).unwrap_or_default()),
            }
        });
        let total = |from: NaiveDate, to: NaiveDate| {
            self.days
                .iter()
                .filter(|held| (from..=to).contains(&held.day))
                .map(|held| outcome_total(held.outcomes))
                .fold(0, u64::saturating_add)
        };
        WeekTotals {
            days,
            this_week: total(monday, through),
            last_week: total(last_monday, last_through),
        }
    }
}

/// The counts' line when the user's own failed to load and none are held.
pub const MY_COUNTS_FAILED: &str = "Couldn't load your counts";

/// The counts' line when everybody's failed to load and none are held.
pub const COUNTS_FAILED: &str = "Couldn't load the counts";

/// The week chart's heading.
pub const THIS_WEEK: &str = "This week";

/// The week chart's one line while this week has no swipes.
pub const NO_SWIPES: &str = "No swipes yet";

/// The week chart's line when the week failed to load and none is held.
pub const WEEK_FAILED: &str = "Couldn't load your week";

/// Each day's letter under its bar, Monday first.
const DAY_LETTERS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

/// Each day's short name at the head of its breakdown, Monday first.
const DAY_NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// One kind of swipe outcome, a segment of a day's bar on the week chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// Added to a deck.
    Added,
    /// Saved to a maybeboard.
    Maybe,
    /// Taken back out of a deck.
    Removed,
    /// Skipped.
    Skipped,
}

impl Outcome {
    /// Every outcome, in the order a bar stacks them from the bottom up and a breakdown lists them.
    pub const ALL: [Self; 4] = [Self::Added, Self::Maybe, Self::Removed, Self::Skipped];

    /// The word after the count in a day's breakdown: "12 added".
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Maybe => "maybe",
            Self::Removed => "removed",
            Self::Skipped => "skipped",
        }
    }

    /// The outcome's name in the chart's key.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Added => "Added",
            Self::Maybe => "Maybe",
            Self::Removed => "Removed",
            Self::Skipped => "Skipped",
        }
    }

    /// How many of `outcomes` were this one.
    #[must_use]
    pub fn count(self, outcomes: HttpSwipeOutcomes) -> u64 {
        match self {
            Self::Added => outcomes.added,
            Self::Maybe => outcomes.maybed,
            Self::Removed => outcomes.removed,
            Self::Skipped => outcomes.skipped,
        }
    }
}

/// One outcome's part of a day's bar, sized by its count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    /// The outcome.
    pub outcome: Outcome,
    /// The day's swipes with that outcome, never zero.
    pub count: u64,
}

/// What a day's place on the week chart holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DayFill {
    /// The day is still to come.
    ToCome,
    /// Today or a day gone by with no swipes: its slot stays empty.
    Empty,
    /// The day's bar.
    Swiped {
        /// The bar's height in percent of the busiest day's, 1 to 100.
        height_pct: u32,
        /// The outcomes the day has any of, in [`Outcome::ALL`]'s order.
        segments: Vec<Segment>,
    },
}

/// One day on the week chart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayBar {
    /// The day's letter under its bar, "M" for Monday.
    pub letter: &'static str,
    /// Whether the day is the server's today.
    pub today: bool,
    /// The bar, an empty slot, or nothing yet.
    pub fill: DayFill,
    /// The day's breakdown, which takes the summary line's place while the day is hovered or focused, "Wed: 12 added, 3 maybe, 40 skipped"; `None` for a day still to come.
    pub detail: Option<String>,
}

impl WeekTotals {
    /// The seven days, Monday first, each bar as tall as its share of the week's busiest day. Today is the last day that has come.
    #[must_use]
    pub fn bars(&self) -> Vec<DayBar> {
        let busiest = self
            .days
            .iter()
            .filter_map(|day| day.outcomes)
            .map(outcome_total)
            .max()
            .unwrap_or(0);
        let today = self.days.iter().rposition(|day| day.outcomes.is_some());
        self.days
            .iter()
            .zip(DAY_LETTERS.into_iter().zip(DAY_NAMES))
            .enumerate()
            .map(|(index, (day, (letter, name)))| {
                let (fill, detail) = match day.outcomes {
                    Some(outcomes) => {
                        (day_fill(outcomes, busiest), Some(breakdown(name, outcomes)))
                    }
                    None => (DayFill::ToCome, None),
                };
                DayBar {
                    letter,
                    today: today == Some(index),
                    fill,
                    detail,
                }
            })
            .collect()
    }

    /// The line over the chart: the week's swipes against the same days last week, "312 swipes, 40 more than this time last week", the count alone ("312 swipes") when those days had none, or [`NO_SWIPES`] while this week has none.
    #[must_use]
    pub fn summary(&self) -> String {
        let this_week = self.this_week;
        if this_week == 0 {
            return NO_SWIPES.to_owned();
        }
        let swipes = if this_week == 1 { "swipe" } else { "swipes" };
        if self.last_week == 0 {
            return format!("{this_week} {swipes}");
        }
        let difference = this_week.abs_diff(self.last_week);
        match this_week.cmp(&self.last_week) {
            Ordering::Greater => {
                format!("{this_week} {swipes}, {difference} more than this time last week")
            }
            Ordering::Less => {
                format!("{this_week} {swipes}, {difference} fewer than this time last week")
            }
            Ordering::Equal => format!("{this_week} {swipes}, same as this time last week"),
        }
    }
}

/// A day's place on the chart from its `outcomes`, its bar scaled to `busiest`, the week's largest day total.
fn day_fill(outcomes: HttpSwipeOutcomes, busiest: u64) -> DayFill {
    let total = outcome_total(outcomes);
    // Rounded up, so a day with a single swipe in a busy week still draws.
    let height = total
        .saturating_mul(100)
        .saturating_add(busiest.saturating_sub(1))
        .checked_div(busiest)
        .filter(|_| total > 0);
    let Some(height) = height else {
        return DayFill::Empty;
    };
    DayFill::Swiped {
        height_pct: u32::try_from(height).unwrap_or(100).min(100),
        segments: Outcome::ALL
            .into_iter()
            .map(|outcome| Segment {
                outcome,
                count: outcome.count(outcomes),
            })
            .filter(|segment| segment.count > 0)
            .collect(),
    }
}

/// A day's breakdown under its short `name`, leaving out outcomes it has none of: "Wed: 12 added, 40 skipped", or "Wed: no swipes".
fn breakdown(name: &str, outcomes: HttpSwipeOutcomes) -> String {
    let parts: Vec<String> = Outcome::ALL
        .into_iter()
        .map(|outcome| (outcome, outcome.count(outcomes)))
        .filter(|(_, count)| *count > 0)
        .map(|(outcome, count)| format!("{count} {}", outcome.word()))
        .collect();
    if parts.is_empty() {
        format!("{name}: no swipes")
    } else {
        format!("{name}: {}", parts.join(", "))
    }
}

/// What the hand draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Hand {
    /// Some card is still on its way: the hand ghosts as a full hand's card shapes.
    Loading,
    /// Some card is still on its way and the hand last dealt is remembered: the hand ghosts as
    /// that hand's places, each given as how many characters its resting label holds, so the
    /// hand that lands takes the room its ghost held.
    Remembered(Vec<usize>),
    /// Every card has settled.
    Dealt {
        /// The cards in the hand's order.
        cards: Vec<HandCard>,
    },
}

impl Hand {
    /// How many places the hand fans: its cards, or while it loads the remembered hand's card
    /// shapes, [`LOADING_PLACES`] of them when none is remembered.
    #[must_use]
    pub fn places(&self) -> usize {
        match self {
            Self::Loading => LOADING_PLACES,
            Self::Remembered(places) => places.len(),
            Self::Dealt { cards } => cards.len(),
        }
    }

    /// How many characters each place's resting label holds, in the hand's order: each card's
    /// short label, and while the hand loads the remembered hand's, or a full hand's when none is
    /// remembered. The default face is monospace, so this stands for their width until the page
    /// measures the words.
    #[must_use]
    pub fn label_chars(&self) -> Vec<usize> {
        match self {
            Self::Loading => GHOST_LABELS
                .iter()
                .map(|label| label.chars().count())
                .collect(),
            Self::Remembered(places) => places.clone(),
            Self::Dealt { cards } => cards
                .iter()
                .map(|card| card.area.short_label().chars().count())
                .collect(),
        }
    }
}

/// Where a card sits in the fanned hand: how far it turns and drops from the hand's middle.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FanPose {
    /// The card's turn, in degrees, negative to the left of the middle.
    pub turn_deg: f64,
    /// How far the card drops below the middle card, in rem.
    pub drop_rem: f64,
}

/// The pose of the card at `index` in a hand of `count`: the middle card upright, the cards out from it turning and dropping along an arc. A small hand steps `FAN_STEP_DEG` from card to card; a bigger one spreads the same arc thinner, so its outer cards never turn past `FAN_MAX_TURN_DEG` or drop past `FAN_MAX_DROP_REM`. A card past the hand stands upright.
#[must_use]
pub fn fan_pose(index: usize, count: usize) -> FanPose {
    let Some((index, count)) = i32::try_from(index)
        .ok()
        .zip(i32::try_from(count).ok())
        .filter(|(index, count)| index < count)
    else {
        return FanPose::default();
    };
    // Half steps from the middle, so an even hand stays symmetric in whole numbers; the outer
    // cards sit `outer` half steps out.
    let half_steps = index
        .saturating_mul(2)
        .saturating_sub(count.saturating_sub(1));
    let outer = count.saturating_sub(1);
    if outer == 0 {
        return FanPose::default();
    }
    let outer_turn = (f64::from(outer) * FAN_STEP_DEG / 2.0).min(FAN_MAX_TURN_DEG);
    let outer_drop = (f64::from(outer.saturating_mul(outer)) * FAN_DROP_REM).min(FAN_MAX_DROP_REM);
    // Where the card sits between the middle (0) and an outer card (1 or -1).
    let reach = f64::from(half_steps) / f64::from(outer);
    FanPose {
        turn_deg: reach * outer_turn,
        drop_rem: reach * reach * outer_drop,
    }
}

/// How many degrees each card in a hand of `count` turns past the card before it in the fanned row:
/// the same between every two neighbors, 0 when the hand holds fewer than two.
#[must_use]
pub fn fan_step(count: usize) -> f64 {
    fan_pose(1, count).turn_deg - fan_pose(0, count).turn_deg
}

/// How far a card turned `turn_deg` about its bottom center reaches past its unturned slot on the
/// side it leans to, in card widths. Its top corner swings out by the card's height times the sine
/// of the turn, and the turn draws that corner in by half the card's width times one less the
/// cosine, so 0.279 of a card at 12 degrees.
#[must_use]
pub fn turned_overhang(turn_deg: f64) -> f64 {
    let turn = turn_deg.abs().to_radians();
    CARD_RATIO * turn.sin() - (1.0 - turn.cos()) / 2.0
}

/// A length the page resolves at its own root size: `rem` root ems plus `px` CSS pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RemPx {
    /// The part that scales with the root font size, in rem.
    pub rem: f64,
    /// The part that stays put, in CSS pixels.
    pub px: f64,
}

impl RemPx {
    /// The length in CSS pixels at a root font size of `font_px`.
    #[must_use]
    pub fn at(self, font_px: f64) -> f64 {
        self.rem * font_px + self.px
    }
}

/// The least strip a covered card shows in the one-row hand, past the card before the next one:
/// `per_card` of the card's width plus `fixed`. That much clears its resting label chip by a
/// quarter rem where the chip's lower edge meets the next card.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LeastStrip {
    /// The part that scales with the card's width, in card widths. Negative when the next card's
    /// lean gives back more than the chip's inset takes.
    pub per_card: f64,
    /// The part that does not.
    pub fixed: RemPx,
}

impl LeastStrip {
    /// The strip in CSS pixels for a card `card_px` wide at a root font size of `font_px`.
    #[must_use]
    pub fn least(self, card_px: f64, font_px: f64) -> f64 {
        self.per_card * card_px + self.fixed.at(font_px)
    }

    /// The strip the hand draws, in CSS pixels, for a card `card_px` wide at a root font size of
    /// `font_px` when each strip's share of the row's spare width is `spare_px`: the least strip
    /// plus the share, up to [`STRIP_MOST`] of the card, never under the least strip and never
    /// wider than the card.
    #[must_use]
    pub fn drawn(self, card_px: f64, font_px: f64, spare_px: f64) -> f64 {
        let least = self.least(card_px, font_px);
        least
            .max((least + spare_px).min(STRIP_MOST * card_px))
            .min(card_px)
    }
}

/// The least strip of the card at `index` in the one-row hand, for a hand whose places' labels
/// hold `label_chars` characters each. The strip holds the chip's inset, padding, border and
/// words and the clear room after it, less the next card's lean: that card turns [`fan_step`]
/// further, so its left edge leans away from the chip by the sine of the step for each pixel above
/// its bottom, and the chip's lower edge sits half a chip under the card's top. The last card
/// shows whole and has no strip, nor does a place past the hand.
#[must_use]
pub fn one_row_strip(index: usize, label_chars: &[usize]) -> Option<LeastStrip> {
    let chars = *label_chars.get(index)?;
    if index.saturating_add(1) >= label_chars.len() {
        return None;
    }
    let lean = fan_step(label_chars.len()).to_radians().sin();
    let chip_half = RemPx {
        rem: CHIP_FONT_REM * CHIP_LINE_EM / 2.0 + CHIP_PAD_Y_REM,
        px: CHIP_BORDER_PX,
    };
    Some(LeastStrip {
        per_card: CHIP_INSET - CARD_RATIO * lean,
        fixed: RemPx {
            rem: 2.0 * CHIP_PAD_X_REM
                + count_f64(chars) * CHIP_FONT_REM * CHIP_CHAR_EM
                + STRIP_GAP_REM
                + chip_half.rem * lean,
            px: 2.0 * CHIP_BORDER_PX + chip_half.px * lean,
        },
    })
}

/// How wide the one-row hand is with every covered card at its [`LeastStrip`]: `per_card` card
/// widths plus `fixed`. The widths count the last card whole and the end cards' turned top
/// corners ([`turned_overhang`] of the outer turn, on each side), so a hand that wide clips
/// nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OneRowFit {
    /// How many cards show only a strip.
    pub strips: usize,
    /// The part that scales with the card's width, in card widths.
    pub per_card: f64,
    /// The part that does not.
    pub fixed: RemPx,
}

impl OneRowFit {
    /// The row's least width with its cards `card_rem` wide.
    #[must_use]
    pub fn width(&self, card_rem: f64) -> RemPx {
        RemPx {
            rem: self.per_card * card_rem + self.fixed.rem,
            px: self.fixed.px,
        }
    }

    /// How wide the row's cards draw, in CSS pixels, when the hand gives them `room_px` at a root
    /// font size of `font_px`, with every strip at its least. Not capped at
    /// [`ONE_ROW_MOST_REM`]; negative when the strips alone need more than the room.
    #[must_use]
    pub fn card(&self, room_px: f64, font_px: f64) -> f64 {
        (room_px - self.fixed.at(font_px)) / self.per_card
    }
}

/// The narrowest and the widest a card in the two-row hand draws while its labels fit, in rem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardBounds {
    /// The narrowest, in rem.
    pub least_rem: f64,
    /// The widest, in rem.
    pub most_rem: f64,
}

impl CardBounds {
    /// How wide the two-row hand aims to draw its cards, in CSS pixels, when the one-row hand
    /// would have `room_px` for its cards at a root font size of `font_px`: [`TWO_ROW_SHARE`] of
    /// its own width, which is wider by [`TWO_ROW_BLEED_REM`] on each side, within the bounds.
    #[must_use]
    pub fn card(&self, room_px: f64, font_px: f64) -> f64 {
        let hand = room_px + 2.0 * TWO_ROW_BLEED_REM * font_px;
        (TWO_ROW_SHARE * hand).clamp(self.least_rem * font_px, self.most_rem * font_px)
    }
}

/// The bounds of a card in the two-row hand of `count`. A hand of one row's worth of cards stands
/// there as a single strip, with no second row to leave room for, so its cards stay at the widest
/// while its labels fit.
#[must_use]
pub fn two_row_bounds(count: usize) -> CardBounds {
    TwoRowHand::of(count).bounds()
}

/// How many rows the hand stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rows {
    /// One fanned row.
    One,
    /// Two rows, or a single strip drawn as the two-row hand's rows are ([`TwoRowHand::of`]).
    Two,
    /// A hand of one row's worth of cards in two balanced rows ([`TwoRowHand::split`]), where its
    /// single strip would cut a label short.
    Split,
}

/// The layout of a hand whose places' labels hold `label_chars` characters each, when the one-row
/// hand would have `room_px` for its cards at a root font size of `font_px`: one row whenever its
/// cards there draw at least as wide as two rows aim to draw them ([`CardBounds::card`]), so the
/// switch to two rows never makes a card smaller. A hand that leaves one row for a single strip
/// splits into two balanced rows only when the strip cannot show every label
/// ([`TwoRowHand::shows_labels`]); the strip's cards are then at [`TWO_ROW_FLOOR_REM`], which no
/// card of the split is narrower than. The page's script picks the layout by the same sums, with
/// the labels' measured widths.
#[must_use]
pub fn rows(label_chars: &[usize], room_px: f64, font_px: f64) -> Rows {
    let count = label_chars.len();
    let strip = TwoRowHand::of(count);
    let one = one_row_fit(label_chars).card(room_px, font_px);
    if one >= strip.bounds().card(room_px, font_px) {
        Rows::One
    } else if TwoRowHand::split(count).is_some()
        && !strip.shows_labels(label_chars, room_px, font_px)
    {
        Rows::Split
    } else {
        Rows::Two
    }
}

/// How the one-row hand fits, for a hand whose places' labels hold `label_chars` characters each,
/// in the hand's order (as [`Hand::label_chars`] gives them).
#[must_use]
pub fn one_row_fit(label_chars: &[usize]) -> OneRowFit {
    let count = label_chars.len();
    let outer = fan_pose(count.saturating_sub(1), count).turn_deg;
    let strips: Vec<LeastStrip> = (0..count)
        .filter_map(|index| one_row_strip(index, label_chars))
        .collect();
    OneRowFit {
        strips: strips.len(),
        per_card: 1.0
            + 2.0 * turned_overhang(outer)
            + strips.iter().map(|strip| strip.per_card).sum::<f64>(),
        fixed: RemPx {
            rem: strips.iter().map(|strip| strip.fixed.rem).sum(),
            px: strips.iter().map(|strip| strip.fixed.px).sum(),
        },
    }
}

/// Where a card stands in the two-row hand: its row, its place in the row and its pose there.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RowPlace {
    /// The card's row, 0 for the top one.
    pub row: usize,
    /// The card's place in its row, 0 for the leftmost.
    pub column: usize,
    /// How many cards its row holds.
    pub row_len: usize,
    /// The card's turn and drop in its row's own small fan.
    pub pose: FanPose,
}

impl RowPlace {
    /// How many cards stand to its right in its row.
    #[must_use]
    pub fn right(&self) -> usize {
        self.row_len.saturating_sub(self.column).saturating_sub(1)
    }

    /// Whether the next card in its row lies over it from the right, so the card shows only a
    /// strip, which has to hold its label.
    #[must_use]
    pub fn covered(&self) -> bool {
        self.right() > 0
    }
}

/// How the two-row hand arranges its cards: how many it shows and how many of them stand in its
/// top row, the rest in the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TwoRowHand {
    /// How many cards the rows show.
    shown: usize,
    /// How many of them stand in the top row.
    top: usize,
}

impl TwoRowHand {
    /// The two-row hand of `count`: every card of a hand of [`TWO_ROW_LEN`] or fewer in the top
    /// row, a single strip, and otherwise the larger half of the cards the two rows show there, so
    /// the rows of a hand of seven hold four and three, of six three each, and of five three and
    /// two.
    #[must_use]
    pub fn of(count: usize) -> Self {
        let shown = count.min(TWO_ROW_HAND);
        let top = if shown <= TWO_ROW_LEN {
            shown
        } else {
            shown.div_ceil(2)
        };
        Self { shown, top }
    }

    /// A single strip's hand of `count` in two balanced rows instead, the larger half on top: four
    /// stand two over two and three two over one. `None` for a hand of fewer than [`SPLIT_LEAST`]
    /// or more than [`TWO_ROW_LEN`], which has no such arrangement.
    #[must_use]
    pub fn split(count: usize) -> Option<Self> {
        (SPLIT_LEAST..=TWO_ROW_LEN).contains(&count).then(|| Self {
            shown: count,
            top: count.div_ceil(2),
        })
    }

    /// How many cards stand in the top row.
    #[must_use]
    pub fn top(&self) -> usize {
        self.top
    }

    /// How many rows hold a card: one for a single strip, none for an empty hand.
    #[must_use]
    pub fn rows(&self) -> usize {
        usize::from(self.shown > 0).saturating_add(usize::from(self.shown > self.top))
    }

    /// The bounds of a card's width. A single strip has no second row to leave room for, so its
    /// cards stay at the widest while its labels fit.
    #[must_use]
    pub fn bounds(&self) -> CardBounds {
        let least_rem = if self.rows() > 1 {
            TWO_ROW_LEAST_REM
        } else {
            TWO_ROW_MOST_REM
        };
        CardBounds {
            least_rem,
            most_rem: TWO_ROW_MOST_REM,
        }
    }

    /// Where the card at `index` stands: the first [`Self::top`] cards in the top row and the rest
    /// in the second, each row a fan of its own, the [`fan_pose`] of the card's place in its row,
    /// its turn scaled by `TWO_ROW_TURN_SCALE` and its drop by `TWO_ROW_DROP_SCALE`. A card past
    /// the ones the rows show has no place.
    #[must_use]
    pub fn place(&self, index: usize) -> Option<RowPlace> {
        if index >= self.shown {
            return None;
        }
        let (row, column, row_len) = if index < self.top {
            (0, index, self.top)
        } else {
            (
                1,
                index.saturating_sub(self.top),
                self.shown.saturating_sub(self.top),
            )
        };
        let FanPose { turn_deg, drop_rem } = fan_pose(column, row_len);
        Some(RowPlace {
            row,
            column,
            row_len,
            pose: FanPose {
                turn_deg: turn_deg * TWO_ROW_TURN_SCALE,
                drop_rem: drop_rem * TWO_ROW_DROP_SCALE,
            },
        })
    }

    /// How many degrees each card turns past the card before it in its row: the same in every row
    /// of two or more cards, 0 when no row holds two.
    #[must_use]
    pub fn turn_step(&self) -> f64 {
        self.place(0)
            .zip(self.place(1))
            .filter(|(first, second)| first.row == second.row)
            .map_or(0.0, |(first, second)| {
                second.pose.turn_deg - first.pose.turn_deg
            })
    }

    /// The label room each row needs, top row first, for a hand whose places' labels hold
    /// `label_chars` characters each, in the hand's order (as [`Hand::label_chars`] gives them).
    /// Places past the ones the rows show count for nothing.
    #[must_use]
    pub fn labels(&self, label_chars: &[usize]) -> Vec<RowLabels> {
        let shown = label_chars
            .get(..label_chars.len().min(self.shown))
            .unwrap_or_default();
        let (top, bottom) = shown.split_at_checked(self.top).unwrap_or((shown, &[]));
        [top, bottom]
            .into_iter()
            .filter(|row| !row.is_empty())
            .map(|row| {
                let covered = row.get(..row.len().saturating_sub(1)).unwrap_or_default();
                RowLabels {
                    strips: covered.len(),
                    chars: covered.iter().sum(),
                }
            })
            .collect()
    }

    /// How each row fits, top row first, for a hand whose places' labels hold `label_chars`
    /// characters each. A covered card's strip holds `TWO_ROW_STRIP_BASE` and its label's words,
    /// less the next card's lean: that card turns [`Self::turn_step`] further, so its left edge
    /// leans away from the chip by the sine of the step for each pixel above its bottom, and the
    /// chip's lower edge sits half a chip under the card's top. Every row counts the top row's end
    /// cards' turned corners ([`turned_overhang`]), the widest in the hand, and a pixel so
    /// rounding never wraps it.
    #[must_use]
    pub fn fits(&self, label_chars: &[usize]) -> Vec<RowFit> {
        let lean = self.turn_step().to_radians().sin();
        let outer = self
            .place(self.top.saturating_sub(1))
            .map_or(0.0, |end| end.pose.turn_deg);
        let chip_half = RemPx {
            rem: TWO_ROW_CHIP_FONT_REM * CHIP_LINE_EM / 2.0,
            px: CHIP_BORDER_PX,
        };
        self.labels(label_chars)
            .into_iter()
            .map(|row| {
                let strips = count_f64(row.strips);
                RowFit {
                    per_card: 1.0 + 2.0 * turned_overhang(outer) - strips * CARD_RATIO * lean,
                    fixed: RemPx {
                        rem: strips * (TWO_ROW_STRIP_BASE.rem + chip_half.rem * lean)
                            + count_f64(row.chars) * TWO_ROW_CHIP_FONT_REM * CHIP_CHAR_EM,
                        px: 1.0 + strips * (TWO_ROW_STRIP_BASE.px + chip_half.px * lean),
                    },
                }
            })
            .collect()
    }

    /// Whether every resting label shows in full, for a hand whose places' labels hold
    /// `label_chars` characters each, when the one-row hand would have `room_px` for its cards at
    /// a root font size of `font_px`: every row's labels leave its cards [`TWO_ROW_FLOOR_REM`] or
    /// more. A row that leaves less keeps its cards at the floor and cuts its labels short.
    #[must_use]
    pub fn shows_labels(&self, label_chars: &[usize], room_px: f64, font_px: f64) -> bool {
        self.fits(label_chars)
            .iter()
            .all(|row| row.card(room_px, font_px) >= TWO_ROW_FLOOR_REM * font_px)
    }

    /// How wide the cards draw, in CSS pixels, for a hand whose places' labels hold `label_chars`
    /// characters each, when the one-row hand would have `room_px` for its cards at a root font
    /// size of `font_px`: what the bounds aim for ([`CardBounds::card`]) or the narrowest any
    /// row's labels leave, never under [`TWO_ROW_FLOOR_REM`].
    #[must_use]
    pub fn card(&self, label_chars: &[usize], room_px: f64, font_px: f64) -> f64 {
        self.fits(label_chars)
            .iter()
            .map(|row| row.card(room_px, font_px))
            .fold(self.bounds().card(room_px, font_px), f64::min)
            .max(TWO_ROW_FLOOR_REM * font_px)
    }

    /// How much of a card's height the rows leave over a gathered card grown by `gather_scale`
    /// about its bottom on the lowest row: the rows' height, each row after the first adding one
    /// less [`TWO_ROW_TUCK`] of a card, less the grown card's. The hand's top padding makes up
    /// what the gathered card's chips need past that.
    #[must_use]
    pub fn gather_head(&self, gather_scale: f64) -> f64 {
        let below = count_f64(self.rows().max(1).saturating_sub(1));
        (1.0 + below * (1.0 - TWO_ROW_TUCK) - gather_scale).max(0.0)
    }

    /// How many rows stand under the card at `index`, which a gathered hand moves it down by to
    /// pile every card on the lowest row. A card the rows hide has none.
    #[must_use]
    pub fn gather_rows(&self, index: usize) -> Option<usize> {
        let place = self.place(index)?;
        Some(self.rows().saturating_sub(place.row).saturating_sub(1))
    }
}

/// How wide a row of the two-row hand is with every covered card at its least strip: `per_card`
/// card widths plus `fixed`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct RowFit {
    /// The part that scales with the card's width, in card widths.
    pub per_card: f64,
    /// The part that does not.
    pub fixed: RemPx,
}

impl RowFit {
    /// How wide the row's labels leave its cards, in CSS pixels, when the one-row hand would have
    /// `room_px` for its cards at a root font size of `font_px`: the two-row hand is wider by
    /// [`TWO_ROW_BLEED_REM`] on each side. Not held to any bound.
    #[must_use]
    pub fn card(&self, room_px: f64, font_px: f64) -> f64 {
        let hand = room_px + 2.0 * TWO_ROW_BLEED_REM * font_px;
        (hand - self.fixed.at(font_px)) / self.per_card
    }
}

/// How many cards stand in the top row of the two-row hand of `count` ([`TwoRowHand::of`]).
#[must_use]
pub fn two_row_top(count: usize) -> usize {
    TwoRowHand::of(count).top()
}

/// Where the card at `index` stands in the two-row hand of `count` ([`TwoRowHand::place`]). A
/// card past the hand or past [`TWO_ROW_HAND`] has no place.
#[must_use]
pub fn two_row_place(index: usize, count: usize) -> Option<RowPlace> {
    TwoRowHand::of(count).place(index)
}

/// How many degrees each card in the two-row hand of `count` turns past the card before it in its
/// row: the same in every row of two or more cards, 0 when no row holds two.
#[must_use]
pub fn two_row_turn_step(count: usize) -> f64 {
    TwoRowHand::of(count).turn_step()
}

/// How much label room a row of the two-row hand needs: how many of its cards are covered by the
/// next one, each showing a strip that holds its label, and how many characters those labels hold
/// together. The row's last card shows whole, so its label needs no room.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RowLabels {
    /// How many of the row's cards show only a strip.
    pub strips: usize,
    /// How many characters the labels on those strips hold together.
    pub chars: usize,
}

/// The label room each row of the two-row hand needs, top row first, for a hand whose places'
/// labels hold `label_chars` characters each ([`TwoRowHand::labels`]). Places past
/// [`TWO_ROW_HAND`] are hidden in two rows and count for nothing.
#[must_use]
pub fn two_row_labels(label_chars: &[usize]) -> Vec<RowLabels> {
    TwoRowHand::of(label_chars.len()).labels(label_chars)
}

/// How much of a card's height the two-row hand of `count` leaves over a gathered card grown by
/// `gather_scale` ([`TwoRowHand::gather_head`]).
#[must_use]
pub fn gather_head(count: usize, gather_scale: f64) -> f64 {
    TwoRowHand::of(count).gather_head(gather_scale)
}

/// How many rows of the two-row hand stand under the card at `index` in a hand of `count`
/// ([`TwoRowHand::gather_rows`]). A card the two rows hide has none.
#[must_use]
pub fn gather_rows(index: usize, count: usize) -> Option<usize> {
    TwoRowHand::of(count).gather_rows(index)
}

/// The most characters a remembered place's label may hold. No resting label is as long.
const REMEMBERED_LABEL_MOST: usize = 32;

/// A dealt hand's places ([`Hand::label_chars`]) and the user it was dealt to, signed out when
/// `None`, as one line for a client's store: the user's id, a bar, then the counts a space apart.
#[must_use]
pub fn places_line(user: Option<Uuid>, places: &[usize]) -> String {
    let owner = user.map_or_else(String::new, |id| id.to_string());
    let counts: Vec<String> = places.iter().map(usize::to_string).collect();
    format!("{owner}|{}", counts.join(" "))
}

/// The places a [`places_line`] holds for `user`, or `None` when the line is another user's or
/// is not one: no bar, something that is not a count, more places than a hand deals, or a label
/// empty or longer than any the hand wears. Every card's resting label has words, so an empty one
/// is a place no hand deals.
#[must_use]
pub fn places_from_line(line: &str, user: Option<Uuid>) -> Option<Vec<usize>> {
    let (owner, counts) = line.split_once('|')?;
    if owner != user.map_or_else(String::new, |id| id.to_string()) {
        return None;
    }
    let places: Vec<usize> = counts
        .split_whitespace()
        .map(|count| count.parse().ok())
        .collect::<Option<_>>()?;
    let fits = places.len() <= LOADING_PLACES
        && places
            .iter()
            .all(|chars| (1..=REMEMBERED_LABEL_MOST).contains(chars));
    fits.then_some(places)
}

/// A count as a float, saturating past `u32::MAX`.
fn count_f64(n: usize) -> f64 {
    u32::try_from(n).map_or_else(|_| f64::from(u32::MAX), f64::from)
}

/// The words before the featured card's countdown, so it reads as the time left until the next
/// featured card rather than a clock time.
pub const NEXT_IN: &str = "Next in";

/// The featured card's countdown to `expires_at` from `now`, as `mm:ss`, `00:00` once it has passed.
#[must_use]
pub fn countdown(expires_at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let left = expires_at
        .signed_duration_since(now)
        .max(TimeDelta::zero())
        .num_seconds();
    format!("{:02}:{:02}", left / 60, left % 60)
}

/// The set the hand shows a card from: the first of the catalog's, which lists sets newest first, that is printed on paper, has cards, and is a set of its own rather than part of another.
#[must_use]
pub fn newest_set(catalog: &[CatalogSet]) -> Option<&CatalogSet> {
    catalog
        .iter()
        .find(|set| !set.digital && set.card_count > 0 && set.parent_set_code.is_none())
}

/// One Explore entry for the day's guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GuideEntry {
    /// The guide's slug, for its page.
    pub slug: &'static str,
    /// The guide's title.
    pub title: &'static str,
    /// The guide's one-line summary.
    pub summary: &'static str,
}

/// Explore's What's new entry: the newest release and its first line.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WhatsNew {
    /// The release's version, as `1.36.3`.
    pub version: String,
    /// The release's first changelog line.
    pub entry: String,
}

/// What Explore lists, each entry only when it has something to say.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Explore {
    /// The day's guide.
    pub guide: Option<GuideEntry>,
    /// The newest shipped release.
    pub whats_new: Option<WhatsNew>,
}

/// Explore from `changelog` and, on a client with guides, `guide_day`, the day whose guide it shows; guides take turns a day at a time.
#[must_use]
pub fn explore(changelog: &HttpChangelog, guide_day: Option<NaiveDate>) -> Explore {
    let guide = guide_day.and_then(|day| {
        let days = usize::try_from(day.num_days_from_ce()).ok()?;
        let guide = GUIDES.get(days.checked_rem(GUIDES.len())?)?;
        Some(GuideEntry {
            slug: guide.slug,
            title: guide.title,
            summary: guide.summary,
        })
    });
    let whats_new = changelog.releases.first().and_then(|release| {
        Some(WhatsNew {
            version: release.version.clone(),
            entry: release.entries.first()?.clone(),
        })
    });
    Explore { guide, whats_new }
}

/// Whether a part of the hand has arrived.
#[derive(Debug, Clone, Default, PartialEq)]
enum Slot<T> {
    /// It is on its way.
    #[default]
    Waiting,
    /// It arrived: the card, or `None` when the user has none or the fetch failed, which
    /// [`Replies`] tells apart.
    Settled(Option<T>),
}

impl<T> Slot<T> {
    /// What arrived, `None` while it is on its way.
    #[expect(
        clippy::option_option,
        reason = "the outer None is still waiting and the inner None arrived with nothing, the same shape as the featured slot it is dealt beside"
    )]
    fn settled(&self) -> Option<Option<&T>> {
        match self {
            Self::Waiting => None,
            Self::Settled(held) => Some(held.as_ref()),
        }
    }
}

/// Where a source the hand deals from stands on this visit.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Reply {
    /// Its fetch is out, or waits on another's reply.
    #[default]
    Pending,
    /// It answered, with a card or with none to give, or the visit asks it for nothing.
    Answered,
    /// Its fetch failed.
    Failed,
}

/// Where each source the hand deals from stands on this visit. A card held from an earlier visit
/// deals at once, so a card settling says nothing about its source; this does.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Replies {
    decks: Reply,
    commander: Reply,
    suggested: Reply,
    maybe: Reply,
    newest_set: Reply,
    home: Reply,
    flavor: Reply,
}

impl Replies {
    /// The replies a visit opens waiting for. A signed-out one asks the user's own sources for
    /// nothing, and a featured card held and not expired is its source's answer.
    fn awaited(signed_in: bool) -> Self {
        let own = if signed_in {
            Reply::Pending
        } else {
            Reply::Answered
        };
        Self {
            decks: own,
            commander: own,
            suggested: own,
            maybe: own,
            newest_set: Reply::Pending,
            home: own,
            flavor: Reply::Answered,
        }
    }
}

impl Replies {
    /// Whether every source answered.
    fn all_answered(self) -> bool {
        [
            self.decks,
            self.commander,
            self.suggested,
            self.maybe,
            self.newest_set,
            self.home,
            self.flavor,
        ]
        .into_iter()
        .all(|reply| reply == Reply::Answered)
    }
}

/// One generation per fetch, so a reply only competes with its own kind.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
struct Generations {
    user: Generation,
    counts: Generation,
    my_counts: Generation,
    play_style: Generation,
    flavor: Generation,
    decks: Generation,
    commander: Generation,
    suggested: Generation,
    maybe: Generation,
    newest_set: Generation,
    home: Generation,
}

/// A part with a Retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// Your decks.
    Decks,
    /// The playstyle summary.
    PlayStyle,
    /// Home's own data, which the week chart draws from.
    Week,
}

/// Where the featured card's fetch stands.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum FlavorFetch {
    /// None is out and the last one, if any, did not fail.
    #[default]
    Idle,
    /// One is out.
    Out,
    /// The last one failed.
    Failed,
}

/// Home for one visit. Starts with nothing held and nothing out; send [`Action::Load`] with what the client holds.
#[derive(Debug, Default, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag belongs to a different part of the page and they change independently"
)]
pub struct State {
    user: Option<Uuid>,
    scope: Scope,
    everybody: Option<Figures>,
    everybody_failed: bool,
    mine: Option<Figures>,
    mine_failed: bool,
    play_style: Option<HttpPlayStyleSummary>,
    play_style_failed: bool,
    /// Whether the user's own counters answered or failed on this visit. Zeros held from an earlier visit may be out of date.
    mine_settled: bool,
    /// Whether the playstyle summary answered or failed on this visit.
    play_style_settled: bool,
    /// Whether the counts and This week stay for the whole visit: the client remembers them, the user swiped or searched since the session began, or picked a scope on them.
    keeps_activity: bool,
    /// Whether the colors bar stays for the whole visit, since the client remembers it.
    keeps_play_style: bool,
    /// Whether the client remembers the counts without the colors bar: the bar stays out until its reply has colors for it.
    keeps_no_play_style: bool,
    /// Whether the client remembers a new account and nothing held says otherwise: a section stays out until a reply has something for it.
    keeps_none: bool,
    flavor: Option<FlavorCard>,
    flavor_fetch: FlavorFetch,
    decks: Option<Vec<DeckProfile>>,
    /// How many rows the client remembers Recent decks standing, for its ghosts.
    deck_rows: Option<usize>,
    decks_failed: bool,
    last_deck: Slot<DeckCommander>,
    suggested: Slot<Card>,
    maybe: Slot<Card>,
    newest_set: Slot<SetCard>,
    most_used: Slot<MostUsed>,
    last_added: Slot<LastAdded>,
    week: Option<Week>,
    /// Whether `week` arrived on this visit. A week carried over from an earlier visit can be from a calendar week gone by.
    week_fresh: bool,
    week_failed: bool,
    /// The places of the hand last dealt, which the card shapes stand for while this one loads.
    ghost: Option<Vec<usize>>,
    replies: Replies,
    generations: Generations,
}

/// The most recently changed deck with a commander, and its commander's printing.
fn last_commander_deck(decks: &[DeckProfile]) -> Option<(&DeckProfile, Uuid)> {
    decks
        .iter()
        .filter_map(|deck| deck.commander_id.map(|id| (deck, id)))
        .max_by_key(|(deck, _)| deck.updated_at)
}

impl State {
    /// Home before [`Action::Load`]: everything ghosts and the scope is the user's own.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order.
    ///
    /// A reply whose ticket a newer fetch of its kind has replaced changes nothing. One featured card fetch is out at a time, so a [`Action::CheckFlavor`] while one is out asks for nothing.
    #[must_use = "the client performs the effects"]
    #[expect(
        clippy::too_many_lines,
        reason = "one flat reducer arm per action, each a ticket check and a hand-off; splitting it scatters the dispatch"
    )]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load(cached) => return self.load(*cached),
            Action::UserLoaded {
                ticket,
                user,
                greeted,
            } => {
                if self.generations.user.is_current(ticket) {
                    return greet(Some(&user), UserSource::Fetched, greeted);
                }
            }
            Action::UserFailed {
                ticket,
                cached,
                greeted,
            } => {
                if self.generations.user.is_current(ticket) {
                    return greet(cached.as_deref(), UserSource::Cached, greeted);
                }
            }
            Action::CountsLoaded { ticket, figures } => {
                if self.generations.counts.is_current(ticket) {
                    self.everybody = Some(figures);
                    self.everybody_failed = false;
                }
            }
            Action::CountsFailed { ticket } => {
                if self.generations.counts.is_current(ticket) {
                    self.everybody_failed = true;
                }
            }
            Action::MyCountsLoaded { ticket, figures } => {
                if self.generations.my_counts.is_current(ticket) {
                    self.mine = Some(figures);
                    self.mine_failed = false;
                    self.mine_settled = true;
                }
            }
            Action::MyCountsFailed { ticket } => {
                if self.generations.my_counts.is_current(ticket) {
                    self.mine_failed = true;
                    self.mine_settled = true;
                }
            }
            Action::PlayStyleLoaded { ticket, summary } => {
                if self.generations.play_style.is_current(ticket) {
                    self.play_style = Some(summary);
                    self.play_style_failed = false;
                    self.play_style_settled = true;
                }
            }
            Action::PlayStyleFailed { ticket } => {
                if self.generations.play_style.is_current(ticket) {
                    self.play_style_failed = true;
                    self.play_style_settled = true;
                }
            }
            Action::DecksLoaded { ticket, decks } => {
                if self.generations.decks.is_current(ticket) {
                    self.decks = Some(decks);
                    self.decks_failed = false;
                    self.replies.decks = Reply::Answered;
                    return self.find_last_deck();
                }
            }
            Action::DecksListed { decks } => {
                if self.user.is_some() && (self.decks.is_none() || self.decks_failed) {
                    self.decks = Some(decks);
                    self.decks_failed = false;
                    if self.replies.decks == Reply::Failed {
                        self.replies.decks = Reply::Answered;
                    }
                    return self.find_last_deck();
                }
            }
            Action::DecksFailed { ticket } => {
                if self.generations.decks.is_current(ticket) {
                    self.decks_failed = true;
                    self.replies.decks = Reply::Failed;
                    // The hand still deals its last deck from the decks held, if any.
                    if self.last_deck == Slot::Waiting {
                        return self.find_last_deck();
                    }
                }
            }
            Action::CheckFlavor { now } => return self.check_flavor(now).into_iter().collect(),
            Action::FlavorLoaded { ticket, flavor } => {
                if self.generations.flavor.is_current(ticket) {
                    self.flavor = Some(*flavor);
                    self.flavor_fetch = FlavorFetch::Idle;
                    self.replies.flavor = Reply::Answered;
                }
            }
            Action::FlavorFailed { ticket } => {
                if self.generations.flavor.is_current(ticket) {
                    self.flavor_fetch = FlavorFetch::Failed;
                    self.replies.flavor = Reply::Failed;
                }
            }
            Action::CommanderLoaded { ticket, card } => {
                if self.generations.commander.is_current(ticket) {
                    self.replies.commander = if card.is_some() {
                        Reply::Answered
                    } else {
                        Reply::Failed
                    };
                    let deck = self.decks.as_deref().and_then(last_commander_deck);
                    self.last_deck =
                        Slot::Settled(deck.zip(card).map(|((deck, _), card)| DeckCommander {
                            deck_id: deck.id,
                            deck_name: deck.name.to_string(),
                            card: *card,
                        }));
                    return self.keep_hand();
                }
            }
            Action::SuggestedLoaded { ticket, card } => {
                if self.generations.suggested.is_current(ticket) {
                    self.suggested = Slot::Settled(card.map(|card| *card));
                    self.replies.suggested = Reply::Answered;
                    return self.keep_hand();
                }
            }
            Action::SuggestedFailed { ticket } => {
                if self.generations.suggested.is_current(ticket) {
                    self.suggested = Slot::Settled(None);
                    self.replies.suggested = Reply::Failed;
                    return self.keep_hand();
                }
            }
            Action::MaybeboardLoaded { ticket, card } => {
                if self.generations.maybe.is_current(ticket) {
                    self.maybe = Slot::Settled(card.map(|card| *card));
                    self.replies.maybe = Reply::Answered;
                    return self.keep_hand();
                }
            }
            Action::MaybeboardFailed { ticket } => {
                if self.generations.maybe.is_current(ticket) {
                    self.maybe = Slot::Settled(None);
                    self.replies.maybe = Reply::Failed;
                    return self.keep_hand();
                }
            }
            Action::NewestSetLoaded { ticket, set } => {
                if self.generations.newest_set.is_current(ticket) {
                    self.newest_set = Slot::Settled(set.map(|set| *set));
                    self.replies.newest_set = Reply::Answered;
                    return self.keep_hand();
                }
            }
            Action::NewestSetFailed { ticket } => {
                if self.generations.newest_set.is_current(ticket) {
                    self.newest_set = Slot::Settled(None);
                    self.replies.newest_set = Reply::Failed;
                    return self.keep_hand();
                }
            }
            Action::HomeLoaded { ticket, home } => {
                if self.generations.home.is_current(ticket) {
                    let HttpHome {
                        through,
                        week,
                        most_used,
                        last_added,
                    } = *home;
                    self.week = Some(Week {
                        through,
                        days: week,
                    });
                    self.week_fresh = true;
                    self.week_failed = false;
                    self.replies.home = Reply::Answered;
                    self.most_used = Slot::Settled(most_used.map(|most_used| MostUsed {
                        card: most_used.card,
                        decks: most_used.decks,
                        of_decks: most_used.of_decks,
                    }));
                    self.last_added = Slot::Settled(last_added.map(|last| LastAdded {
                        deck_id: last.deck_id,
                        deck_name: last.deck_name,
                        card: last.card,
                    }));
                    return self.keep_hand();
                }
            }
            Action::HomeFailed { ticket } => {
                if self.generations.home.is_current(ticket) {
                    self.week_failed = true;
                    self.replies.home = Reply::Failed;
                    if self.most_used == Slot::Waiting {
                        self.most_used = Slot::Settled(None);
                    }
                    if self.last_added == Slot::Waiting {
                        self.last_added = Slot::Settled(None);
                    }
                    return self.keep_hand();
                }
            }
            Action::RetryCounts => return self.fetch_counts().into_iter().collect(),
            Action::RetryDecks => return self.retry(Part::Decks).into_iter().collect(),
            Action::RetryPlayStyle => return self.retry(Part::PlayStyle).into_iter().collect(),
            Action::RetryWeek => return self.retry(Part::Week).into_iter().collect(),
            Action::PickScope {
                scope,
                mine_fresh,
                everybody_fresh,
            } => {
                if scope == self.scope {
                    return Vec::new();
                }
                self.scope = scope;
                self.keeps_activity = true;
                let mut effects = vec![Effect::SaveScope(scope)];
                let fresh = match scope {
                    Scope::Everybody => everybody_fresh,
                    Scope::OnlyMe => mine_fresh,
                };
                if !fresh {
                    effects.extend(self.fetch_counts());
                }
                return effects;
            }
            Action::Go(destination) => return vec![Effect::Navigate(destination)],
        }
        Vec::new()
    }

    /// Takes in what the client holds and asks for what is missing or old: the user and settings with a session, everybody's counters unless fresh, the user's own when they show and are not fresh, the summary, the decks and the hand's cards with a session, and the featured card when none is held or it expired. Then offers the first-login hint.
    fn load(&mut self, cached: Cached) -> Vec<Effect> {
        let Cached {
            user,
            scope,
            everybody,
            mine,
            play_style,
            flavor,
            decks,
            hand,
            places,
            sections,
            deck_rows,
            active,
            now,
        } = cached;
        // Zeros are asked for again however new, since the first deck or swipe ends them.
        let mine_fresh = mine.is_some_and(|m| m.age == Age::Fresh && m.figures != Figures::ZERO);
        let everybody_fresh = everybody.is_some_and(|e| e.age == Age::Fresh);
        self.user = user;
        self.scope = scope;
        self.everybody = everybody.map(|e| e.figures);
        self.mine = mine.map(|m| m.figures);
        self.mine_failed = false;
        self.play_style = play_style;
        self.play_style_failed = false;
        self.mine_settled = false;
        self.play_style_settled = false;
        self.flavor = flavor;
        self.flavor_fetch = FlavorFetch::Idle;
        self.decks = decks;
        self.decks_failed = false;
        self.ghost = places;
        if let Some(held) = hand {
            self.last_deck = Slot::Settled(held.last_deck);
            self.suggested = Slot::Settled(held.suggested);
            self.maybe = Slot::Settled(held.maybe);
            self.newest_set = Slot::Settled(held.newest_set);
            self.most_used = Slot::Settled(held.most_used);
            self.last_added = Slot::Settled(held.last_added);
            self.week = held.week;
        } else {
            self.last_deck = Slot::Waiting;
            self.suggested = Slot::Waiting;
            self.maybe = Slot::Waiting;
            self.newest_set = Slot::Waiting;
            self.most_used = Slot::Waiting;
            self.last_added = Slot::Waiting;
            self.week = None;
        }
        self.week_fresh = false;
        self.week_failed = false;
        self.replies = Replies::awaited(user.is_some());
        self.keep_sections(sections, active);
        self.deck_rows = deck_rows;

        let mut effects = Vec::new();
        if user.is_some() {
            effects.push(Effect::FetchUser(self.generations.user.next_ticket()));
            effects.push(Effect::FetchSettings);
        }
        if !everybody_fresh {
            effects.push(self.fetch_everybody());
        }
        if !mine_fresh {
            effects.extend(self.fetch_my_counts());
        }
        if user.is_some() {
            effects.push(Effect::FetchPlayStyle(
                self.generations.play_style.next_ticket(),
            ));
            effects.push(Effect::FetchDecks(self.generations.decks.next_ticket()));
            effects.push(Effect::FetchSuggested(
                self.generations.suggested.next_ticket(),
            ));
            effects.push(Effect::FetchMaybeboard(
                self.generations.maybe.next_ticket(),
            ));
            effects.push(Effect::FetchHome(self.generations.home.next_ticket()));
        } else {
            self.last_deck = Slot::Settled(None);
            self.suggested = Slot::Settled(None);
            self.maybe = Slot::Settled(None);
            self.most_used = Slot::Settled(None);
            self.last_added = Slot::Settled(None);
        }
        effects.push(Effect::FetchNewestSet(
            self.generations.newest_set.next_ticket(),
        ));
        effects.extend(self.check_flavor(now));
        effects.push(Effect::OfferHint(OneTimeHint::FirstLogin));
        effects
    }

    /// Once the decks land: asks for the last deck's commander when it is not the one held, or settles the card as none when no deck has a commander.
    fn find_last_deck(&mut self) -> Vec<Effect> {
        let Some((deck, card_id)) = self.decks.as_deref().and_then(last_commander_deck) else {
            self.last_deck = Slot::Settled(None);
            self.replies.commander = Reply::Answered;
            return self.keep_hand();
        };
        let (deck_id, deck_name) = (deck.id, deck.name.to_string());
        if let Slot::Settled(Some(held)) = &mut self.last_deck
            && held.deck_id == deck_id
            && held.card.scryfall_data.id == card_id
        {
            held.deck_name = deck_name;
            self.replies.commander = Reply::Answered;
            return self.keep_hand();
        }
        self.last_deck = Slot::Waiting;
        self.replies.commander = Reply::Pending;
        vec![Effect::FetchCommander {
            ticket: self.generations.commander.next_ticket(),
            card_id,
        }]
    }

    /// Asks the client to keep the hand once every card of it has settled.
    fn keep_hand(&self) -> Vec<Effect> {
        let (
            Slot::Settled(last_deck),
            Slot::Settled(suggested),
            Slot::Settled(maybe),
            Slot::Settled(newest_set),
            Slot::Settled(most_used),
            Slot::Settled(last_added),
        ) = (
            &self.last_deck,
            &self.suggested,
            &self.maybe,
            &self.newest_set,
            &self.most_used,
            &self.last_added,
        )
        else {
            return Vec::new();
        };
        if self.user.is_none() {
            return Vec::new();
        }
        vec![Effect::KeepHand(Box::new(HeldHand {
            last_deck: last_deck.clone(),
            suggested: suggested.clone(),
            maybe: maybe.clone(),
            newest_set: newest_set.clone(),
            most_used: most_used.clone(),
            last_added: last_added.clone(),
            week: self.week.clone(),
        }))]
    }

    /// Asks for the counters the scope shows.
    fn fetch_counts(&mut self) -> Option<Effect> {
        match self.scope {
            Scope::Everybody => Some(self.fetch_everybody()),
            Scope::OnlyMe => self.fetch_my_counts(),
        }
    }

    /// Asks for everybody's counters.
    fn fetch_everybody(&mut self) -> Effect {
        self.everybody_failed = false;
        Effect::FetchCounts(self.generations.counts.next_ticket())
    }

    /// Asks for the user's own counters when they show and there is a user to ask for.
    fn fetch_my_counts(&mut self) -> Option<Effect> {
        if self.scope != Scope::OnlyMe || self.user.is_none() {
            return None;
        }
        self.mine_failed = false;
        Some(Effect::FetchMyCounts(
            self.generations.my_counts.next_ticket(),
        ))
    }

    /// Asks for the featured card when none is held or it expired by `now`, unless a fetch is out.
    fn check_flavor(&mut self, now: DateTime<Utc>) -> Option<Effect> {
        let stale = self.flavor.as_ref().is_none_or(|f| f.is_expired(now));
        if !stale || self.flavor_fetch == FlavorFetch::Out {
            return None;
        }
        self.flavor_fetch = FlavorFetch::Out;
        self.replies.flavor = Reply::Pending;
        Some(Effect::FetchFlavor(self.generations.flavor.next_ticket()))
    }

    /// A part's Retry: fetches it again, with a user.
    fn retry(&mut self, part: Part) -> Option<Effect> {
        self.user?;
        match part {
            Part::Decks => {
                self.decks_failed = false;
                self.replies.decks = Reply::Pending;
                Some(Effect::FetchDecks(self.generations.decks.next_ticket()))
            }
            Part::PlayStyle => {
                self.play_style_failed = false;
                Some(Effect::FetchPlayStyle(
                    self.generations.play_style.next_ticket(),
                ))
            }
            Part::Week => {
                self.week_failed = false;
                self.replies.home = Reply::Pending;
                Some(Effect::FetchHome(self.generations.home.next_ticket()))
            }
        }
    }

    /// Whose counters the counts line shows.
    #[must_use]
    pub fn scope(&self) -> Scope {
        self.scope
    }

    /// The counts line's three figures for the scope, each `None` while it loads. The user's own, never fetched and failed, are zeros, which [`Self::counts_failed`] stands in front of.
    #[must_use]
    pub fn figures(&self) -> Figures {
        match self.scope {
            Scope::Everybody => self.everybody,
            Scope::OnlyMe => self
                .mine
                .or_else(|| self.mine_failed.then_some(Figures::ZERO)),
        }
        .unwrap_or_default()
    }

    /// What the counts say in their place when the scope's failed to load and none are held. Figures held show even after a failed refetch.
    #[must_use]
    pub fn counts_failed(&self) -> Option<&'static str> {
        match self.scope {
            Scope::Everybody => {
                (self.everybody_failed && self.everybody.is_none()).then_some(COUNTS_FAILED)
            }
            Scope::OnlyMe => (self.mine_failed && self.mine.is_none()).then_some(MY_COUNTS_FAILED),
        }
    }

    /// What Recent decks draws: the most recently changed decks first. Decks held show even after a failed refetch.
    #[must_use]
    pub fn recent_decks(&self) -> RecentDecks {
        match &self.decks {
            Some(decks) if decks.is_empty() => RecentDecks::Empty,
            Some(decks) => {
                let mut latest: Vec<&DeckProfile> = decks.iter().collect();
                latest.sort_by_key(|deck| Reverse(deck.updated_at));
                RecentDecks::Loaded(latest.into_iter().take(LATEST_DECKS).cloned().collect())
            }
            None if self.decks_failed => RecentDecks::Failed,
            None => RecentDecks::Loading,
        }
    }

    /// How many ghost rows Recent decks draws while the decks load: as many as it last stood, or [`LATEST_DECKS`] when the client remembers none.
    #[must_use]
    pub fn deck_ghosts(&self) -> usize {
        self.deck_rows.unwrap_or(LATEST_DECKS)
    }

    /// How many rows Recent decks stands, for the client to remember for the user's next Home. `None` until there are decks to count.
    #[must_use]
    pub fn kept_deck_rows(&self) -> Option<usize> {
        self.user?;
        Some(self.decks.as_ref()?.len().min(LATEST_DECKS))
    }

    /// The shapes of the rows Recent decks stands, for the client to remember beside their count, so the next Home's ghosts stand as tall as the rows. `None` until there are decks.
    #[must_use]
    pub fn kept_deck_shapes(&self) -> Option<Vec<DeckShape>> {
        self.user?;
        match self.recent_decks() {
            RecentDecks::Loaded(decks) => Some(decks.iter().map(DeckShape::of).collect()),
            RecentDecks::Loading | RecentDecks::Empty | RecentDecks::Failed => None,
        }
    }

    /// What the week chart draws on `today`, the device's date now. A week held shows even after a failed refetch, unless it is carried over from a visit in an earlier calendar week: that one is no longer this week, so it counts as none held.
    #[must_use]
    pub fn week(&self, today: NaiveDate) -> WeekView {
        if self.user.is_none() {
            return WeekView::SignedOut;
        }
        let shown = self
            .week
            .as_ref()
            .filter(|week| self.week_fresh || !week.ended_before(today));
        match (shown, self.week_failed) {
            (Some(week), _) => WeekView::Loaded(week.totals()),
            (None, true) => WeekView::Failed,
            (None, false) => WeekView::Loading,
        }
    }

    /// Whether this week had a swipe, for the client to remember, so the next Home's chart loads at the height it lands at. `None` until the week arrives on this visit.
    #[must_use]
    pub fn kept_week(&self) -> Option<KeptWeek> {
        self.user?;
        let week = self.week.as_ref().filter(|_| self.week_fresh)?;
        Some(KeptWeek::of(&week.totals()))
    }

    /// Takes what the client remembers of the user's sections, and whether they were `active` since the session began. What a load holds already outweighs a remembered new account.
    fn keep_sections(&mut self, sections: Option<KeptSections>, active: bool) {
        self.keeps_activity =
            active || matches!(sections, Some(KeptSections::Activity | KeptSections::All));
        self.keeps_play_style = sections == Some(KeptSections::All);
        self.keeps_none =
            sections == Some(KeptSections::None) && !self.keeps_activity && !self.has_activity();
        self.keeps_no_play_style = sections == Some(KeptSections::Activity);
    }

    /// Whether anything held shows the user has ever created a deck, searched or swiped.
    fn has_activity(&self) -> bool {
        self.mine.is_some_and(|mine| {
            [mine.decks_created, mine.searches, mine.cards_swiped]
                .into_iter()
                .flatten()
                .any(|count| count > 0)
        }) || self.decks.as_ref().is_some_and(|decks| !decks.is_empty())
            || self.week.as_ref().is_some_and(|week| !week.days.is_empty())
    }

    /// Which sections the page draws. A section is left out only on this visit's word that the user has nothing for it, or the last visit's until this one's lands: a load that failed draws it with its message, and All, everybody's counts, always has something to show. Once drawn, a section stays for the visit.
    #[must_use]
    pub fn sections(&self) -> Sections {
        if self.user.is_none() {
            return Sections::default();
        }
        let unknown = if self.keeps_none {
            Presence::Nothing
        } else {
            Presence::Unknown
        };
        let activity = if self.keeps_activity
            || self.scope == Scope::Everybody
            || self.has_activity()
            // They failed, or their Retry is out: the section is on the page already.
            || (self.mine_settled && self.mine.is_none())
        {
            Presence::Something
        } else if self.mine_settled && self.replies.decks != Reply::Pending {
            Presence::Nothing
        } else {
            unknown
        };
        let play_style = match self.play_style() {
            PlayStyle::Colors { .. } | PlayStyle::Failed => Presence::Something,
            _ if self.keeps_play_style => Presence::Something,
            // A Retry is out: the bar is on the page already.
            PlayStyle::Loading if self.play_style_settled => Presence::Something,
            PlayStyle::Empty if self.play_style_settled => Presence::Nothing,
            PlayStyle::Loading | PlayStyle::Empty if self.keeps_no_play_style => Presence::Nothing,
            PlayStyle::Loading | PlayStyle::Empty => unknown,
        };
        Sections {
            activity,
            play_style,
        }
    }

    /// The sections for the client to remember for the user's next Home, `None` until the replies that tell have answered. A load that failed tells nothing.
    #[must_use]
    pub fn kept_sections(&self) -> Option<KeptSections> {
        if self.user.is_none() || !self.play_style_settled || self.play_style_failed {
            return None;
        }
        if self.has_activity() {
            return Some(match self.play_style() {
                PlayStyle::Colors { .. } => KeptSections::All,
                PlayStyle::Loading | PlayStyle::Empty | PlayStyle::Failed => KeptSections::Activity,
            });
        }
        (self.sections().none() && !self.mine_failed && self.replies.decks != Reply::Failed)
            .then_some(KeptSections::None)
    }

    /// What the colors bar draws. A summary held shows even after a failed refetch.
    #[must_use]
    pub fn play_style(&self) -> PlayStyle {
        match &self.play_style {
            Some(summary) => summary
                .color_map
                .as_ref()
                .map(ColorCounts::from)
                .filter(ColorCounts::has_cards)
                .filter(|_| summary.deck_count > 0)
                .map_or(PlayStyle::Empty, |counts| PlayStyle::Colors {
                    shares: counts.shares(),
                    mostly: counts.mostly(),
                }),
            None if self.play_style_failed => PlayStyle::Failed,
            None => PlayStyle::Loading,
        }
    }

    /// The hand: the last deck's commander, the suggested commander, the newest maybeboard entry, the most used card, the featured card, the newest set's card and the last card added, each only when the user has one. It ghosts until every card has settled.
    #[must_use]
    pub fn hand(&self) -> Hand {
        let featured = match (&self.flavor, self.flavor_fetch) {
            (Some(flavor), _) => Some(Some(flavor)),
            (None, FlavorFetch::Failed) => Some(None),
            (None, FlavorFetch::Idle | FlavorFetch::Out) => None,
        };
        let (
            Some(last_deck),
            Some(suggested),
            Some(maybe),
            Some(most_used),
            Some(featured),
            Some(newest_set),
            Some(last_added),
        ) = (
            self.last_deck.settled(),
            self.suggested.settled(),
            self.maybe.settled(),
            self.most_used.settled(),
            featured,
            self.newest_set.settled(),
            self.last_added.settled(),
        )
        else {
            return match &self.ghost {
                Some(places) => Hand::Remembered(places.clone()),
                None if self.sections().none() || self.has_no_deck() => {
                    Hand::Remembered(self.new_account_places())
                }
                None => Hand::Loading,
            };
        };
        let featured = featured.and_then(|flavor| {
            let data = &flavor.card.scryfall_data;
            let slug = slug::card_slug(&data.name)?;
            Some(HandCard::of(
                Area::Featured(flavor.expires_at),
                &flavor.card,
                Destination::Card {
                    slug: slug.as_str().to_owned(),
                    id: data.id,
                },
            ))
        });
        let cards = [
            last_deck.map(|held| {
                HandCard::of(
                    Area::LastDeck(held.deck_name.clone()),
                    &held.card,
                    Destination::Deck(held.deck_id),
                )
            }),
            suggested.map(|card| HandCard::of(Area::Suggested, card, Destination::Commanders)),
            maybe
                .map(|card| HandCard::of(Area::Maybeboard, card, Destination::CommanderMaybeboard)),
            most_used.map(|most_used| {
                HandCard::of(Area::MostUsed, &most_used.card, Destination::Playstyle)
            }),
            featured,
            newest_set.map(|set| {
                HandCard::of(
                    Area::NewestSet(set.name.clone()),
                    &set.card,
                    Destination::Set(set.code.clone()),
                )
            }),
            last_added.map(|last| {
                HandCard::of(Area::LastAdded, &last.card, Destination::Deck(last.deck_id))
            }),
        ]
        .into_iter()
        .flatten()
        .collect();
        Hand::Dealt { cards }
    }

    /// Whether the user's playstyle summary counts no deck, so the hand deals no card of one.
    fn has_no_deck(&self) -> bool {
        self.play_style
            .as_ref()
            .is_some_and(|summary| summary.deck_count == 0)
    }

    /// Whether the hand's loading shape is still a guess the next replies could change, so the page
    /// waits to show it and all under it. That is with no deck, where a hand of two stands taller
    /// than one of three or four, until the commander cards say how many it holds. A page the
    /// client remembers shows at once.
    #[must_use]
    pub fn hand_unplaced(&self) -> bool {
        let remembered = self.ghost.is_some()
            || self.keeps_none
            || self.keeps_play_style
            || self.keeps_no_play_style;
        !remembered
            && self.has_no_deck()
            && (self.suggested.settled().is_none() || self.maybe.settled().is_none())
    }

    /// The places a new account's hand holds while it loads: the featured card and the newest set's, which everyone is dealt, after whichever commander cards have arrived.
    fn new_account_places(&self) -> Vec<usize> {
        let arrived = |slot: &Slot<Card>| slot.settled().flatten().is_some();
        [
            (COMMANDERS, arrived(&self.suggested)),
            (MAYBEBOARD, arrived(&self.maybe)),
            (FEATURED_SHORT, true),
            (SET_SHORT, true),
        ]
        .into_iter()
        .filter(|(_, dealt)| *dealt)
        .map(|(label, _)| label.chars().count())
        .collect()
    }

    /// The places of the hand dealt ([`Hand::label_chars`]), for the client to remember as what the next visit's loading hand stands for. `None` until the hand is dealt and every source it deals from has answered on this visit: a source that failed, or whose fetch is still out behind a card held from an earlier visit, leaves the hand short of what the user has, and a short hand remembered would ghost the next visit wrong.
    #[must_use]
    pub fn dealt_places(&self) -> Option<Vec<usize>> {
        if !self.replies.all_answered() {
            return None;
        }
        let hand = self.hand();
        matches!(hand, Hand::Dealt { .. }).then(|| hand.label_chars())
    }
}

/// The greeting for `user`, if any: [`Effect::MarkGreeted`] first when it is the launch's hello, then its toast.
fn greet(user: Option<&User>, source: UserSource, greeted: bool) -> Vec<Effect> {
    let Some(greeting) = user.and_then(|u| home::greeting(u, source, greeted)) else {
        return Vec::new();
    };
    let mut effects = Vec::new();
    if greeting.uses_greeting() {
        effects.push(Effect::MarkGreeted);
    }
    effects.push(Effect::Toast(greeting.toast()));
    effects
}
