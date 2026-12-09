//! What each part of Home draws, worked out from the data it holds: the activity line, this week,
//! Playstyle, the hand, Recent decks and Explore.

use chrono::{DateTime, Datelike, NaiveDate, Utc};
use uuid::Uuid;
use zwipe_core::content::changelog::RELEASES;
use zwipe_core::content::guides::{GUIDES, Guide};
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::colors::Color;
use zwipe_core::domain::card::scryfall_data::image_uris::ImageSize;
use zwipe_core::domain::card::slug::card_slug;
use zwipe_core::domain::deck::DeckProfile;
use zwipe_core::http::contracts::suggestions::{
    HttpCommanderSuggestions, HttpHome, HttpHomeWeek, HttpPlayStyleSummary,
};

use super::Destination;
use crate::colors::ColorCounts;
use crate::home::{Figures, Scope};

/// The activity line's heading.
pub const ACTIVITY: &str = "Activity";

/// The line You shows for a user with nothing counted yet, in place of a row of zeros.
pub const NO_COUNTS: &str = "Your counts start with your first deck";

/// This week's heading.
pub const THIS_WEEK: &str = "This week";

/// This week's line while the user has no swipe this week.
pub const NO_SWIPES: &str = "Your swipes show up here";

/// A hovered day's chip for a day with no swipes.
pub const NO_SWIPES_DAY: &str = "No swipes";

/// Playstyle's heading.
pub const PLAYSTYLE: &str = "Playstyle";

/// Playstyle's line before any deck has a card.
pub const NO_COLORS: &str = "Your colors show up once you build a deck";

/// Recent decks' heading.
pub const RECENT_DECKS: &str = "Recent decks";

/// Recent decks' one entry for a user with no deck.
pub const FIRST_DECK: &str = "Create your first deck";

/// Recent decks' line when the decks failed to load and none are held.
pub const DECKS_FAILED: &str = "Couldn't load your decks";

/// Explore's heading.
pub const EXPLORE: &str = "Explore";

/// The hand's card back's label, for a user with no deck.
pub const YOUR_FIRST_DECK: &str = "Your first deck";

/// The button on the hand's card back.
pub const CREATE_DECK: &str = "Create deck";

/// How many decks Recent decks lists, the most recently changed first.
pub const RECENT: usize = 4;

/// The most cards the hand shows on a phone.
pub const PHONE_HAND: usize = 5;

/// How far into Home's data a user is, which sets how its empty parts look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Level {
    /// No deck with a card: site-wide counts, empty slots with one line each.
    New,
    /// One deck: real numbers, and empty days as faint slots.
    Low,
    /// More than one deck.
    Full,
}

impl Level {
    /// The level a playstyle summary with `deck_count` decks puts the user at.
    #[must_use]
    pub fn of(deck_count: u32) -> Self {
        match deck_count {
            0 => Self::New,
            1 => Self::Low,
            _ => Self::Full,
        }
    }
}

/// One figure on the activity line: the number and the words after it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Stat {
    /// The number, grouped by thousands.
    pub value: String,
    /// The words after it, singular for one.
    pub words: &'static str,
}

/// What the activity line shows after its heading and the You | All choice.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ActivityLine {
    /// The counts are out: three ghost figures.
    Loading,
    /// Decks created, searches and swipes.
    Stats(Vec<Stat>),
    /// You with nothing counted: [`NO_COUNTS`].
    Nothing,
}

/// The activity line for `figures`, You's figures all zero being [`ActivityLine::Nothing`].
#[must_use]
pub fn activity_line(scope: Scope, figures: Option<Figures>) -> ActivityLine {
    let Some(figures) = figures else {
        return ActivityLine::Loading;
    };
    let [Some(decks), Some(searches), Some(swipes)] = figures.values() else {
        return ActivityLine::Loading;
    };
    if scope == Scope::OnlyMe && decks == 0 && searches == 0 && swipes == 0 {
        return ActivityLine::Nothing;
    }
    let stat = |n: u64, one: &'static str, many: &'static str| Stat {
        value: orangui_core::number::with_separators(n),
        words: if n == 1 { one } else { many },
    };
    ActivityLine::Stats(vec![
        stat(decks, "deck created", "decks created"),
        stat(searches, "search", "searches"),
        stat(swipes, "swipe", "swipes"),
    ])
}

/// A swipe's outcome, as the week's bars stack them from the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// Added to a deck: green.
    Added,
    /// Saved to a maybeboard: yellow.
    Maybe,
    /// Skipped: gray.
    Skipped,
}

impl Outcome {
    /// Bottom to top, as the bars stack them and the key lists them.
    pub const ALL: [Self; 3] = [Self::Added, Self::Maybe, Self::Skipped];

    /// The outcome's name in the key and the chips.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Added => "Added",
            Self::Maybe => "Maybe",
            Self::Skipped => "Skipped",
        }
    }

    /// The class that colors it.
    #[must_use]
    pub fn class(self) -> &'static str {
        match self {
            Self::Added => "outcome-added",
            Self::Maybe => "outcome-maybe",
            Self::Skipped => "outcome-skipped",
        }
    }
}

/// One day of the week's chart.
#[derive(Debug, Clone, PartialEq)]
pub struct WeekDay {
    /// The weekday's letter under its bar.
    pub letter: &'static str,
    /// The weekday's name, in its chip and for screen readers.
    pub name: &'static str,
    /// Whether it is today, whose letter is filled.
    pub today: bool,
    /// Whether it is after today, with nothing to show yet.
    pub future: bool,
    /// The number over the bar; `None` leaves the place blank.
    pub total: Option<u32>,
    /// Each outcome and its count, bottom to top, zeros left out.
    pub parts: Vec<(Outcome, u32)>,
    /// The bar's height as a share of the tallest day's, 0 to 100.
    pub height: f64,
    /// Whether the day draws a faint empty slot.
    pub slot: bool,
}

/// What This week draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Week {
    /// The week is out: ghost bars.
    Loading,
    /// No swipe this week: the letters over faint slots and [`NO_SWIPES`].
    Empty(Vec<WeekDay>),
    /// The bars with their summary and key.
    Bars {
        /// The week so far, bold.
        total: u32,
        /// The words after it.
        line: String,
        /// Monday to Sunday.
        days: Vec<WeekDay>,
        /// Each outcome's count over the week, for the key.
        key: Vec<(Outcome, u32)>,
    },
}

/// Monday to Sunday: letter and name.
const WEEKDAYS: [(&str, &str); 7] = [
    ("M", "Monday"),
    ("T", "Tuesday"),
    ("W", "Wednesday"),
    ("T", "Thursday"),
    ("F", "Friday"),
    ("S", "Saturday"),
    ("S", "Sunday"),
];

/// The smallest bar a day with swipes draws, in percent of the tallest, so it still shows.
const BAR_SLIVER: f64 = 4.0;

/// This week as `week` has it, for a user at `level`.
#[must_use]
pub fn week(week: &HttpHomeWeek, level: Level) -> Week {
    let today = usize::try_from(week.through.weekday().num_days_from_monday()).unwrap_or(0);
    let total = |added: u32, maybed: u32, skipped: u32| {
        added.saturating_add(maybed).saturating_add(skipped)
    };
    let totals: Vec<u32> = week
        .days
        .iter()
        .map(|d| total(d.added, d.maybed, d.skipped))
        .collect();
    let so_far: u32 = totals.iter().fold(0, |sum, n| sum.saturating_add(*n));
    let tallest = totals.iter().copied().max().unwrap_or(0).max(1);
    let days: Vec<WeekDay> = week
        .days
        .iter()
        .zip(WEEKDAYS)
        .enumerate()
        .map(|(i, (day, (letter, name)))| {
            let future = i > today;
            let n = totals.get(i).copied().unwrap_or(0);
            let parts: Vec<(Outcome, u32)> = Outcome::ALL
                .into_iter()
                .zip([day.added, day.maybed, day.skipped])
                .filter(|(_, count)| *count > 0)
                .collect();
            let height = if n == 0 {
                0.0
            } else {
                (f64::from(n) / f64::from(tallest) * 100.0).max(BAR_SLIVER)
            };
            let shows_zero = level == Level::Full;
            WeekDay {
                letter,
                name,
                today: i == today,
                future,
                total: (!future && (n > 0 || shows_zero)).then_some(n),
                parts,
                height,
                slot: level != Level::Full && n == 0,
            }
        })
        .collect();
    if so_far == 0 {
        return Week::Empty(days);
    }
    let then = total(
        week.last_week.added,
        week.last_week.maybed,
        week.last_week.skipped,
    );
    let noun = if so_far == 1 { "swipe" } else { "swipes" };
    let line = if then == 0 {
        format!("{noun} so far, your first week")
    } else if so_far == then {
        format!("{noun} so far, as many as this time last week")
    } else {
        let (gap, word) = if so_far > then {
            (so_far.saturating_sub(then), "more")
        } else {
            (then.saturating_sub(so_far), "fewer")
        };
        format!("{noun} so far, {gap} {word} than this time last week")
    };
    let key = Outcome::ALL
        .into_iter()
        .map(|outcome| {
            let count = week.days.iter().fold(0_u32, |sum, d| {
                sum.saturating_add(match outcome {
                    Outcome::Added => d.added,
                    Outcome::Maybe => d.maybed,
                    Outcome::Skipped => d.skipped,
                })
            });
            (outcome, count)
        })
        .collect();
    Week::Bars {
        total: so_far,
        line,
        days,
        key,
    }
}

/// One color's segment of the Playstyle bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    /// The color, `None` for colorless.
    pub color: Option<Color>,
    /// The color's name in its chip.
    pub name: &'static str,
    /// Its cards, which set its width against the others'.
    pub cards: u32,
    /// Its share of every card, rounded, under the segment.
    pub pct: u32,
}

impl Segment {
    /// The mana font's letter for its pip: `w` to `g`, `c` for colorless.
    #[must_use]
    pub fn symbol(&self) -> &'static str {
        match self.color {
            Some(Color::White) => "w",
            Some(Color::Blue) => "u",
            Some(Color::Black) => "b",
            Some(Color::Red) => "r",
            Some(Color::Green) => "g",
            None => "c",
        }
    }

    /// Its hover chip: `Red 14%`.
    #[must_use]
    pub fn chip(&self) -> String {
        format!("{} {}%", self.name, self.pct)
    }
}

/// What Playstyle draws.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayStyle {
    /// The summary is out: a ghost bar.
    Loading,
    /// No deck has a card: a faint bar and [`NO_COLORS`].
    Empty,
    /// The summary line and the bar.
    Bar {
        /// `Mostly white and green`, or for one deck `Black and green, from your one deck`.
        line: String,
        /// WUBRG then colorless, each with cards.
        segments: Vec<Segment>,
    },
}

/// A color's name, lower case.
fn color_word(color: Color) -> &'static str {
    match color {
        Color::White => "white",
        Color::Blue => "blue",
        Color::Black => "black",
        Color::Red => "red",
        Color::Green => "green",
    }
}

/// `white and green`: the top two colors by cards, colorless left out, in WUBRG order on a tie.
fn top_colors(counts: &ColorCounts) -> Option<String> {
    let mut colored: Vec<(Color, u32)> = Color::all()
        .into_iter()
        .zip(counts.cards)
        .filter(|(_, n)| *n > 0)
        .collect();
    colored.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let words: Vec<&str> = colored
        .into_iter()
        .take(2)
        .map(|(c, _)| color_word(c))
        .collect();
    match words.as_slice() {
        [] => None,
        [one] => Some((*one).to_owned()),
        [first, second, ..] => Some(format!("{first} and {second}")),
    }
}

/// `word` with its first letter capitalized.
fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// Playstyle as `summary` has it.
#[must_use]
pub fn play_style(summary: &HttpPlayStyleSummary) -> PlayStyle {
    let Some(counts) = summary
        .color_map
        .as_ref()
        .map(ColorCounts::from)
        .filter(|c| summary.deck_count > 0 && c.has_cards())
    else {
        return PlayStyle::Empty;
    };
    let all = counts
        .cards
        .iter()
        .fold(counts.colorless, |sum, n| sum.saturating_add(*n))
        .max(1);
    let pct = |n: u32| {
        n.saturating_mul(100)
            .saturating_add(all / 2)
            .checked_div(all)
            .unwrap_or(0)
    };
    let segments = Color::all()
        .into_iter()
        .map(Some)
        .zip(counts.cards)
        .chain([(None, counts.colorless)])
        .filter(|(_, n)| *n > 0)
        .map(|(color, cards)| Segment {
            color,
            name: color.map_or("Colorless", |c| match c {
                Color::White => "White",
                Color::Blue => "Blue",
                Color::Black => "Black",
                Color::Red => "Red",
                Color::Green => "Green",
            }),
            cards,
            pct: pct(cards),
        })
        .collect();
    let top = top_colors(&counts).unwrap_or_else(|| "colorless".to_owned());
    let line = if summary.deck_count == 1 {
        format!("{}, from your one deck", capitalized(&top))
    } else {
        format!("Mostly {top}")
    };
    PlayStyle::Bar { line, segments }
}

/// Which card of the hand a card is, which names its chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    /// The most recently changed deck's commander.
    LastDeck,
    /// A commander suggested for the user.
    SuggestedCommander,
    /// The newest commander in the commander maybeboard.
    CommanderMaybeboard,
    /// The card on the most of the user's decks.
    PetCard,
    /// The featured card, with the time to the next one.
    Featured,
    /// A card from the newest set.
    NewestSet,
    /// The card most recently added to a deck.
    LastCardAdded,
    /// A card back for a user with no deck, with [`CREATE_DECK`] on it.
    FirstDeck,
}

impl Slot {
    /// The chip over the card when it is lifted.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::LastDeck => "Last deck touched",
            Self::SuggestedCommander => "Suggested commander",
            Self::CommanderMaybeboard => "Commander maybeboard",
            Self::PetCard => "Pet card",
            Self::Featured => "Featured card",
            Self::NewestSet => "Newest set",
            Self::LastCardAdded => "Last card added",
            Self::FirstDeck => YOUR_FIRST_DECK,
        }
    }
}

/// One card in the hand.
#[derive(Debug, Clone, PartialEq)]
pub struct HandCard {
    /// Which card it is.
    pub slot: Slot,
    /// The card's name, for screen readers; [`CREATE_DECK`] for the card back.
    pub name: String,
    /// The card's image; `None` for the card back.
    pub image: Option<String>,
    /// Where a click goes.
    pub destination: Destination,
    /// Whether a phone shows it: a phone holds at most [`PHONE_HAND`].
    pub phone: bool,
    /// When the featured card changes, for its chip's countdown.
    pub expires_at: Option<DateTime<Utc>>,
}

/// What the hand draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Hand {
    /// The hand's data is out: ghost cards.
    Loading,
    /// The cards, left to right.
    Cards(Vec<HandCard>),
}

/// The full-card image behind an art crop's URL: Scryfall keeps both under one path.
#[must_use]
pub fn card_image_from_art(art_crop: &str) -> Option<String> {
    art_crop
        .contains("/art_crop/")
        .then(|| art_crop.replacen("/art_crop/", "/normal/", 1))
}

/// A card's normal image.
fn image(card: &Card) -> Option<String> {
    card.scryfall_data
        .primary_image_url(ImageSize::Normal)
        .map(str::to_owned)
}

/// The card page for `card`.
fn card_page(card: &Card) -> Destination {
    card_slug(&card.scryfall_data.name).map_or(Destination::Commanders, |slug| {
        Destination::Card(slug.to_string())
    })
}

/// What the hand holds besides Home's own call.
#[derive(Debug, Clone, Copy)]
pub struct HandParts<'a> {
    /// Home's call.
    pub home: &'a HttpHome,
    /// The user's decks, newest first.
    pub decks: &'a [RecentDeck],
    /// The first suggested commander.
    pub suggestion: Option<&'a Card>,
    /// The featured card and when it changes.
    pub featured: Option<(&'a Card, DateTime<Utc>)>,
}

/// The hand: Last deck touched, Suggested commander, Commander maybeboard, Pet card, Featured
/// card, Newest set and Last card added, each when it has a card; a user with no deck gets the
/// card back last. A phone keeps [`PHONE_HAND`], dropping Newest set, then Last card added, then
/// Commander maybeboard, then Pet card.
#[must_use]
pub fn hand(parts: HandParts<'_>) -> Vec<HandCard> {
    let HandParts {
        home,
        decks,
        suggestion,
        featured,
    } = parts;
    let card = |slot: Slot, c: &Card, destination: Destination| {
        image(c).map(|image| HandCard {
            slot,
            name: c.scryfall_data.name.clone(),
            image: Some(image),
            destination,
            phone: true,
            expires_at: None,
        })
    };
    let last_deck = decks.first().and_then(|deck| {
        let image = deck.art.first().and_then(|art| card_image_from_art(art))?;
        Some(HandCard {
            slot: Slot::LastDeck,
            name: deck
                .commanders
                .first()
                .cloned()
                .unwrap_or_else(|| deck.name.clone()),
            image: Some(image),
            destination: Destination::Deck(deck.id),
            phone: true,
            expires_at: None,
        })
    });
    let hand = &home.hand;
    let mut cards: Vec<HandCard> = [
        last_deck,
        suggestion.and_then(|c| card(Slot::SuggestedCommander, c, Destination::Commanders)),
        hand.maybeboard_newest.as_ref().and_then(|c| {
            card(
                Slot::CommanderMaybeboard,
                c,
                Destination::CommanderMaybeboard,
            )
        }),
        hand.pet
            .as_ref()
            .and_then(|p| card(Slot::PetCard, &p.card, Destination::Playstyle)),
        featured.and_then(|(c, expires_at)| {
            card(Slot::Featured, c, card_page(c)).map(|h| HandCard {
                expires_at: Some(expires_at),
                ..h
            })
        }),
        hand.newest_set
            .as_ref()
            .and_then(|s| card(Slot::NewestSet, &s.card, Destination::Set(s.code.clone()))),
        hand.last_added
            .as_ref()
            .and_then(|l| card(Slot::LastCardAdded, &l.card, Destination::Deck(l.deck_id))),
    ]
    .into_iter()
    .flatten()
    .collect();
    if decks.is_empty() {
        cards.push(HandCard {
            slot: Slot::FirstDeck,
            name: CREATE_DECK.to_owned(),
            image: None,
            destination: Destination::CreateDeck,
            phone: true,
            expires_at: None,
        });
    }
    for dropped in [
        Slot::NewestSet,
        Slot::LastCardAdded,
        Slot::CommanderMaybeboard,
        Slot::PetCard,
    ] {
        if cards.iter().filter(|c| c.phone).count() <= PHONE_HAND {
            break;
        }
        if let Some(c) = cards.iter_mut().find(|c| c.slot == dropped) {
            c.phone = false;
        }
    }
    cards
}

/// The countdown on the featured card's chip at `now`: `mm:ss` to `expires_at`, never below
/// `00:00`.
#[must_use]
pub fn countdown(expires_at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let left = expires_at
        .signed_duration_since(now)
        .num_seconds()
        .clamp(0, 59 * 60 + 59);
    format!(
        "{:02}:{:02}",
        left.checked_div(60).unwrap_or(0),
        left.checked_rem(60).unwrap_or(0)
    )
}

/// One deck in Recent decks, drawn by the shared deck entry, with what the hand and Explore read from it.
#[derive(Debug, Clone, PartialEq)]
pub struct RecentDeck {
    /// The deck, which the shared deck entry draws.
    pub profile: DeckProfile,
    /// The deck's id, for the route it opens.
    pub id: Uuid,
    /// The deck's name.
    pub name: String,
    /// The command zone's art crops, the commander's first.
    pub art: Vec<String>,
    /// The command zone's card names.
    pub commanders: Vec<String>,
    /// When it last changed, which orders the list.
    pub updated_at: Option<DateTime<Utc>>,
}

impl From<&DeckProfile> for RecentDeck {
    fn from(profile: &DeckProfile) -> Self {
        Self {
            profile: profile.clone(),
            id: profile.id,
            name: profile.name.to_string(),
            art: crate::deck::command_zone::art(profile)
                .into_iter()
                .map(str::to_owned)
                .collect(),
            commanders: [
                &profile.commander_name,
                &profile.partner_commander_name,
                &profile.background_name,
                &profile.signature_spell_name,
            ]
            .into_iter()
            .flatten()
            .cloned()
            .collect(),
            updated_at: profile.updated_at,
        }
    }
}

/// The user's decks as Recent decks takes them, the most recently changed first.
#[must_use]
pub fn recent_decks(profiles: &[DeckProfile]) -> Vec<RecentDeck> {
    let mut decks: Vec<RecentDeck> = profiles.iter().map(RecentDeck::from).collect();
    decks.sort_by_key(|d| std::cmp::Reverse(d.updated_at));
    decks
}

/// What Recent decks draws.
#[derive(Debug, Clone, PartialEq)]
pub enum Decks {
    /// The decks are out and none are held: ghost rows.
    Loading,
    /// The fetch failed and none are held: [`DECKS_FAILED`] and Retry.
    Failed,
    /// No deck: the one [`FIRST_DECK`] entry.
    Empty,
    /// The [`RECENT`] most recently changed decks.
    Rows(Vec<RecentDeck>),
}

/// What an Explore entry shows at its left.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Thumb {
    /// A card's art crop.
    Art(String),
    /// A set's symbol, by its code.
    Set(String),
    /// A guide's question mark.
    Guide,
    /// What's new's spark.
    New,
}

/// One Explore entry: a thumb, a bold line and a muted hint, a click away from its area.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ExploreEntry {
    /// Its thumb.
    pub thumb: Thumb,
    /// Its line.
    pub line: String,
    /// Its hint.
    pub hint: String,
    /// Where a click goes.
    pub destination: Destination,
}

/// `black and green`, or one color's word, from `colors` in WUBRG order.
fn colors_phrase(colors: &[Color]) -> Option<String> {
    let words: Vec<&str> = colors.iter().map(|c| color_word(*c)).collect();
    match words.as_slice() {
        [] => None,
        [one] => Some((*one).to_owned()),
        [rest @ .., last] => Some(format!("{} and {last}", rest.join(", "))),
    }
}

/// The suggested commander's entry: for a user with decks, the colors it shares with them; for a
/// new user, or one it shares no color with, that it is popular.
fn suggestion_entry(
    suggestions: &HttpCommanderSuggestions,
    level: Level,
    newest: Option<&RecentDeck>,
) -> Option<ExploreEntry> {
    let first = suggestions.suggestions.first()?;
    let data = &first.card.scryfall_data;
    let mut shared: Vec<(Color, u32)> = first
        .reasons
        .colors
        .iter()
        .filter_map(|a| Color::try_from(a.color.as_str()).ok().map(|c| (c, a.decks)))
        .collect();
    shared.sort_by_key(|(c, _)| Color::all().iter().position(|x| x == c));
    let colors: Vec<Color> = shared.iter().map(|(c, _)| *c).collect();
    let hint = match (level, colors_phrase(&colors)) {
        (Level::New, _) | (_, None) => "Popular on Zwipe".to_owned(),
        (Level::Low, Some(phrase)) => match newest {
            Some(deck) => format!(
                "Suggested commander: {phrase}, like your {} deck",
                deck.name
            ),
            None => format!("Suggested commander: fits your {phrase} decks"),
        },
        (Level::Full, Some(phrase)) => {
            let decks = shared.iter().map(|(_, n)| *n).max().unwrap_or(0);
            format!(
                "Suggested commander: fits your {phrase} decks, {decks} of {}",
                suggestions.deck_count
            )
        }
    };
    Some(ExploreEntry {
        thumb: data
            .art_crop_url()
            .map_or(Thumb::Guide, |url| Thumb::Art(url.to_owned())),
        line: data.name.clone(),
        hint,
        destination: Destination::Commanders,
    })
}

/// The guide Explore shows on `day`, a different one each day.
#[must_use]
pub fn guide_of_the_day(day: NaiveDate) -> Option<&'static Guide> {
    let count = GUIDES.len();
    let index = usize::try_from(day.num_days_from_ce())
        .unwrap_or(0)
        .checked_rem(count)?;
    GUIDES.get(index)
}

/// The newest release's version without a zero patch, `v1.35` or `v1.31.2`.
fn version_label() -> Option<(String, String)> {
    let release = RELEASES.first()?;
    let v = release.version;
    let label = if v.patch == 0 {
        format!("v{}.{}", v.major, v.minor)
    } else {
        format!("v{v}")
    };
    let headline = release
        .entries
        .first()
        .map_or_else(String::new, |e| capitalized(e));
    Some((label, headline))
}

/// What Explore holds besides its fixed entries.
#[derive(Debug, Clone, Copy)]
pub struct ExploreParts<'a> {
    /// The user's level.
    pub level: Level,
    /// The suggested commanders, once fetched.
    pub suggestions: Option<&'a HttpCommanderSuggestions>,
    /// Home's call, for the newest set.
    pub home: Option<&'a HttpHome>,
    /// The newest deck, for a one-deck user's suggestion line.
    pub newest: Option<&'a RecentDeck>,
    /// Today, which picks the guide.
    pub today: NaiveDate,
}

/// Explore: the suggested commander, the newest set, a guide and what's new, each when it has
/// something to show.
#[must_use]
pub fn explore(parts: ExploreParts<'_>) -> Vec<ExploreEntry> {
    let ExploreParts {
        level,
        suggestions,
        home,
        newest,
        today,
    } = parts;
    let set = home
        .and_then(|h| h.hand.newest_set.as_ref())
        .map(|set| ExploreEntry {
            thumb: Thumb::Set(set.code.clone()),
            line: set.name.clone(),
            hint: "Newest set".to_owned(),
            destination: Destination::Set(set.code.clone()),
        });
    let guide = guide_of_the_day(today).map(|g| ExploreEntry {
        thumb: Thumb::Guide,
        line: g.title.to_owned(),
        hint: format!("Guide: {}", g.summary),
        destination: Destination::Guide(g.slug),
    });
    let new = version_label().map(|(version, headline)| ExploreEntry {
        thumb: Thumb::New,
        line: format!("What's new: {version}"),
        hint: headline,
        destination: Destination::About,
    });
    [
        suggestions.and_then(|s| suggestion_entry(s, level, newest)),
        set,
        guide,
        new,
    ]
    .into_iter()
    .flatten()
    .collect()
}
