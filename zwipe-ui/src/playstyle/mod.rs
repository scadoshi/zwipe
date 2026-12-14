//! The Playstyle screen's pure helpers, ported from the app's `suggested_commanders.rs`: color identities and the Show row's filter, the list's empty lines, a suggestion's reasons, the profile's Summary, Card roles and Oracle tags, and the Staples panel's Type and Color filters.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use uuid::Uuid;
use zwipe_core::domain::card::scryfall_data::colors::{self, Color};
use zwipe_core::domain::card::search_card::card_type::CardType;
use zwipe_core::domain::card::search_card::type_line;
use zwipe_core::domain::card::{card_role, oracle_tag};
use zwipe_core::domain::deck::deck_profile::DeckProfile;
use zwipe_core::http::contracts::suggestions::{
    HttpBuilderProfile, HttpColorAffinity, HttpProfileRole, HttpProfileTag, HttpSharedTag,
    HttpStaple, MAX_SUGGESTION_LIMIT,
};
use zwipe_core::text;

use crate::commander::maybeboard::NO_MATCH;

/// Suggestions the list shows; a shorter list after a dropped row refetches.
pub const LIST_SIZE: usize = 10;

/// Suggestions fetched and held, the server's maximum; the list shows the first [`LIST_SIZE`] of them and Swipe deals them all.
pub const HELD_SIZE: u32 = MAX_SUGGESTION_LIMIT;

/// The impact the top tag reads.
pub const TOP_IMPACT: u32 = 100;

/// Rows the oracle tags table shows: the user's 10 most impactful tags. The profile sends more so each card role can reveal its own tags.
pub const TAG_TABLE_ROWS: usize = 10;

/// Decks a tag has to be in to rank in the oracle tags table, so one card in one deck can't outrank a tag the user builds around. A profile with fewer decks ranks every tag.
pub const TAG_MIN_DECKS: u32 = 2;

/// The Staples Type row's card types, in the row's fixed order.
pub const STAPLE_TYPES: [CardType; 7] = [
    CardType::Creature,
    CardType::Artifact,
    CardType::Enchantment,
    CardType::Instant,
    CardType::Sorcery,
    CardType::Planeswalker,
    CardType::Land,
];

/// The items whose `colors` are exactly `identity`, in the order given; every item when `identity` is `None` (the All chip). The server already spreads its 100 across identities, so this is a plain predicate over that order and applies no cap.
pub fn of_identity<T: Clone>(
    items: &[T],
    colors: impl Fn(&T) -> &[Color],
    identity: Option<&[Color]>,
) -> Vec<T> {
    items
        .iter()
        .filter(|item| identity.is_none_or(|wanted| colors::identity_of(colors(item)) == wanted))
        .cloned()
        .collect()
}

/// The first [`LIST_SIZE`] of a filtered list, the rows the screen shows.
pub fn shown<T: Clone>(filtered: &[T]) -> Vec<T> {
    filtered.iter().take(LIST_SIZE).cloned().collect()
}

/// The name shown beside an identity's pips: none for a single color, the identity's name otherwise ("Azorius", "Five-color", "Colorless").
#[must_use]
pub fn identity_label(identity: &[Color]) -> Option<&'static str> {
    (identity.len() != 1).then(|| colors::identity_name(identity))
}

/// The list's empty state under a Show chip whose commanders are all gone, "No Jeskai commanders in your top 100". The names that describe rather than name (colorless, mono-color, five-color) go lowercase mid-sentence.
#[must_use]
pub fn empty_identity_line(identity: &[Color]) -> String {
    let identity = colors::identity_of(identity);
    let name = colors::identity_name(&identity);
    let name = match identity.len() {
        0 | 1 | 5 => name.to_lowercase(),
        _ => name.to_owned(),
    };
    format!("No {name} commanders in your top 100")
}

/// The line in place of an empty Suggested list. `of_identity` is the held list narrowed to the
/// Show `identity` alone, before the screen's filter: the identity's own line,
/// [`empty_identity_line`], when an identity is picked and nothing of it is held, else
/// [`NO_MATCH`], since the filter let nothing through.
#[must_use]
pub fn suggested_empty_line<T>(of_identity: &[T], identity: Option<&[Color]>) -> String {
    match identity {
        Some(identity) if of_identity.is_empty() => empty_identity_line(identity),
        Some(_) | None => NO_MATCH.to_owned(),
    }
}

/// A staple's share of the user's decks for its row header, rounded half up, "67%". `None` with no decks to count against.
#[must_use]
pub fn staple_percent(decks: u32, deck_count: u32) -> Option<String> {
    u64::from(decks)
        .checked_mul(200)
        .and_then(|doubled| doubled.checked_add(u64::from(deck_count)))
        .and_then(|sum| sum.checked_div(u64::from(deck_count).checked_mul(2)?))
        .map(|percent| format!("{percent}%"))
}

/// "deck" for one deck, "decks" otherwise.
fn decks_noun(deck_count: u32) -> &'static str {
    if deck_count == 1 { "deck" } else { "decks" }
}

/// A staple's deck count for its expanded detail, "4 of 6 decks".
#[must_use]
pub fn staple_decks(decks: u32, deck_count: u32) -> String {
    let noun = decks_noun(deck_count);
    format!("{decks} of {deck_count} {noun}")
}

/// A deck a staple is in, named from the user's deck list.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StapleDeck {
    /// The deck's id, which opens it.
    pub id: Uuid,
    /// The deck's name.
    pub name: String,
}

impl From<&DeckProfile> for StapleDeck {
    fn from(deck: &DeckProfile) -> Self {
        Self {
            id: deck.id,
            name: deck.name.to_string(),
        }
    }
}

/// The decks behind a staple's `deck_ids`, in the order the server sent
/// them (most recently updated first), each named from `decks`, the user's
/// deck list. An id the list doesn't hold, such as a deck deleted since the
/// profile was built, is left out. Empty when the server sent no ids, so the
/// staple's chip stays its plain count.
#[must_use]
pub fn named_staple_decks(deck_ids: &[Uuid], decks: &[StapleDeck]) -> Vec<StapleDeck> {
    deck_ids
        .iter()
        .filter_map(|id| decks.iter().find(|deck| deck.id == *id).cloned())
        .collect()
}

/// A WUBRG code's lowercase name, `None` for anything else.
fn color_name(code: &str) -> Option<&'static str> {
    match code {
        "W" => Some("white"),
        "U" => Some("blue"),
        "B" => Some("black"),
        "R" => Some("red"),
        "G" => Some("green"),
        _ => None,
    }
}

/// One line per color the user builds in, in the order the server sent (most decks first). A color code outside WUBRG is skipped.
#[must_use]
pub fn color_lines(colors: &[HttpColorAffinity], deck_count: u32) -> Vec<String> {
    let noun = decks_noun(deck_count);
    colors
        .iter()
        .filter_map(|c| {
            let name = color_name(&c.color)?;
            let decks = c.decks;
            Some(format!(
                "You build in {name} ({decks} of your {deck_count} {noun})"
            ))
        })
        .collect()
}

/// A suggestion's shared tags grouped for its reasons: the roles in order of first appearance (the tags come strongest first), each role's tags, and the role-less tags for the "Other" bucket.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedTags {
    /// The roles, in order of first appearance.
    pub roles: Vec<String>,
    /// Each role's tags.
    pub by_role: BTreeMap<String, Vec<String>>,
    /// The tags with no role, the Other bucket.
    pub other: Vec<String>,
}

/// The shared tags in the shape the app's `CardRoleChips` takes.
#[must_use]
pub fn group_shared_tags(tags: &[HttpSharedTag]) -> SharedTags {
    let mut grouped = SharedTags::default();
    for tag in tags {
        match &tag.role {
            Some(role) => {
                if !grouped.roles.contains(role) {
                    grouped.roles.push(role.clone());
                }
                grouped
                    .by_role
                    .entry(role.clone())
                    .or_default()
                    .push(tag.slug.clone());
            }
            None => grouped.other.push(tag.slug.clone()),
        }
    }
    grouped
}

/// A Summary row's value: an identity drawn as pips, and its deck count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryValue {
    /// The colors drawn as pips in WUBRG order; empty for colorless.
    pub pips: Vec<Color>,
    /// The deck count after the pips with its unit, "6 decks", so it never reads as a card count
    /// beside the Colors chart's.
    pub count: String,
}

/// The Summary section's rows: the deck count, then the most common color set and the top color, each absent when the profile has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSummary {
    /// The Decks row's value, the bare count.
    pub decks: String,
    /// The top identity with its count; `None` when the profile has none.
    pub color_set: Option<SummaryValue>,
    /// The color in the most decks with its count; `None` when no color parses.
    pub color: Option<SummaryValue>,
}

/// A deck count with its unit: "1 deck", "6 decks".
fn decks_count(decks: u32) -> String {
    if decks == 1 {
        format!("{decks} deck")
    } else {
        format!("{decks} decks")
    }
}

/// The Summary rows from the profile. The top color is the first WUBRG color the server sent, which is the one in the most decks; codes outside WUBRG are skipped.
#[must_use]
pub fn profile_summary(profile: &HttpBuilderProfile) -> ProfileSummary {
    let color_set = profile.top_identity.as_ref().map(|top| {
        let parsed: Vec<Color> = top
            .colors
            .iter()
            .filter_map(|code| Color::try_from(code.as_str()).ok())
            .collect();
        SummaryValue {
            pips: colors::identity_of(&parsed),
            count: decks_count(top.decks),
        }
    });
    let color = profile.colors.iter().find_map(|c| {
        let color = Color::try_from(c.color.as_str()).ok()?;
        Some(SummaryValue {
            pips: vec![color],
            count: decks_count(c.decks),
        })
    });
    ProfileSummary {
        decks: profile.deck_count.to_string(),
        color_set,
        color,
    }
}

/// One row of a profile table, the Card roles and Oracle tags tables' shared shape: a chip, then a Decks, a Cards and an Impact bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileRow {
    /// The role or oracle tag slug, the row's identity.
    pub key: String,
    /// What the row's chip reads: the role's label or the tag's display name.
    pub label: String,
    /// Profiled decks carrying the tag, or a tag under the role.
    pub decks: u32,
    /// Cards carrying the tag, or a tag under the role, across those decks.
    pub cards: u32,
    /// The row's score against the top row's, rounded, the top row reading [`TOP_IMPACT`]. `None` when no row scores above 0.
    pub impact: Option<u32>,
    /// Whether a tap opens something under the row: always for a tag, and for a role only when a tag under it was sent.
    pub revealable: bool,
}

/// Which bar columns a profile table draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BarColumns {
    /// Decks, Cards and Impact.
    #[default]
    All,
    /// Decks alone, for rows whose server sends no cards or score.
    DecksOnly,
}

/// Whether the server sent these roles with their cards and score. An older server sends neither, so every role reads 0 for both.
fn roles_carry_impact(roles: &[HttpProfileRole]) -> bool {
    roles.iter().any(|r| r.cards > 0 || r.score > 0.0)
}

/// The bar columns the Card roles table draws: all three, or Decks alone when no role carries cards or a score.
#[must_use]
pub fn role_columns(roles: &[HttpProfileRole]) -> BarColumns {
    if roles_carry_impact(roles) {
        BarColumns::All
    } else {
        BarColumns::DecksOnly
    }
}

/// One row per role, labeled as the deck role chart labels the role and keyed by the role slug: highest score first with the role slug between equals, its impact scaled so the top role reads [`TOP_IMPACT`]. When no role carries cards or a score the rows keep the order sent (most decks first) and have no impact. A role with none of `tags` under it has nothing to reveal.
#[must_use]
pub fn role_rows(roles: &[HttpProfileRole], tags: &[HttpProfileTag]) -> Vec<ProfileRow> {
    let mut ranked: Vec<&HttpProfileRole> = roles.iter().collect();
    let max = if roles_carry_impact(roles) {
        ranked.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.role.cmp(&b.role))
        });
        ranked.iter().map(|r| r.score).fold(0.0, f64::max)
    } else {
        0.0
    };
    ranked
        .into_iter()
        .map(|r| ProfileRow {
            key: r.role.clone(),
            label: text::sentence_case(&card_role::role_label(&r.role)),
            decks: r.decks,
            cards: r.cards,
            impact: impact(r.score, max),
            revealable: tags
                .iter()
                .any(|t| t.role.as_deref() == Some(r.role.as_str())),
        })
        .collect()
}

/// How long each profile table bar draws: every column's bars scale to that column's own
/// most, so the longest bar in a column fills it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileBars {
    decks: u32,
    cards: u32,
    impact: u32,
}

impl ProfileBars {
    /// The column mosts of `rows`.
    #[must_use]
    pub fn of(rows: &[ProfileRow]) -> Self {
        Self {
            decks: rows.iter().map(|r| r.decks).max().unwrap_or(0),
            cards: rows.iter().map(|r| r.cards).max().unwrap_or(0),
            impact: rows.iter().filter_map(|r| r.impact).max().unwrap_or(0),
        }
    }

    /// `row`'s Decks bar, as a percent of its column.
    #[must_use]
    pub fn decks(&self, row: &ProfileRow) -> u32 {
        share(row.decks, self.decks)
    }

    /// `row`'s Cards bar, as a percent of its column.
    #[must_use]
    pub fn cards(&self, row: &ProfileRow) -> u32 {
        share(row.cards, self.cards)
    }

    /// `row`'s Impact bar, as a percent of its column, or `None` when the row has no impact.
    #[must_use]
    pub fn impact(&self, row: &ProfileRow) -> Option<u32> {
        row.impact.map(|impact| share(impact, self.impact))
    }
}

/// `value` as a whole percent of `most`, 0 when `most` is 0.
fn share(value: u32, most: u32) -> u32 {
    if most == 0 {
        return 0;
    }
    let percent = u64::from(value.min(most))
        .saturating_mul(100)
        .checked_div(u64::from(most))
        .unwrap_or(0);
    u32::try_from(percent).unwrap_or(100)
}

/// `score` against `max` on a 0 to [`TOP_IMPACT`] scale, rounded. `None` when `max` is not above 0; a negative or NaN score reads 0.
#[must_use]
pub fn impact(score: f64, max: f64) -> Option<u32> {
    if max.is_nan() || max <= 0.0 {
        return None;
    }
    let scaled = (score.max(0.0) / max * f64::from(TOP_IMPACT)).round();
    // There is no TryFrom from f64 to an integer, so find the whole number instead.
    Some(
        (0..=TOP_IMPACT)
            .find(|n| f64::from(*n) >= scaled)
            .unwrap_or(TOP_IMPACT),
    )
}

/// One row per oracle tag in at least [`TAG_MIN_DECKS`] of the profile's `deck_count` decks (every tag when it has fewer), in the order sent (highest score first), the first [`TAG_TABLE_ROWS`] only, its impact scaled so the top of those tags reads [`TOP_IMPACT`].
#[must_use]
pub fn tag_rows(tags: &[HttpProfileTag], deck_count: u32) -> Vec<ProfileRow> {
    let min_decks = TAG_MIN_DECKS.min(deck_count);
    let ranked: Vec<&HttpProfileTag> = tags.iter().filter(|t| t.decks >= min_decks).collect();
    let max = ranked.iter().map(|t| t.score).fold(0.0, f64::max);
    ranked
        .into_iter()
        .take(TAG_TABLE_ROWS)
        .map(|t| ProfileRow {
            key: t.slug.clone(),
            label: oracle_tag::display_name(&t.slug),
            decks: t.decks,
            cards: t.cards,
            impact: impact(t.score, max),
            revealable: true,
        })
        .collect()
}

/// The profile's tags under `role`, highest score first.
#[must_use]
pub fn role_tags(tags: &[HttpProfileTag], role: &str) -> Vec<String> {
    tags.iter()
        .filter(|t| t.role.as_deref() == Some(role))
        .map(|t| t.slug.clone())
        .collect()
}

/// A chip on the Staples Color row: one color, or colorless.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StapleColor {
    /// Cards whose color identity includes the color.
    Of(Color),
    /// Cards with an empty color identity.
    Colorless,
}

impl StapleColor {
    /// Every chip in the row's order: WUBRG, then colorless.
    #[must_use]
    pub fn all() -> [Self; 6] {
        let [white, blue, black, red, green] = Color::all();
        [
            Self::Of(white),
            Self::Of(blue),
            Self::Of(black),
            Self::Of(red),
            Self::Of(green),
            Self::Colorless,
        ]
    }

    /// Whether `identity` falls under the chip. A multicolor identity falls under each of its colors.
    #[must_use]
    pub fn matches(self, identity: &[Color]) -> bool {
        match self {
            Self::Of(color) => identity.contains(&color),
            Self::Colorless => identity.is_empty(),
        }
    }

    /// What the chip draws: the color's one pip, or no pips, which reads "Colorless".
    #[must_use]
    pub fn pips(self) -> Vec<Color> {
        match self {
            Self::Of(color) => vec![color],
            Self::Colorless => Vec::new(),
        }
    }
}

/// A staple's type line, its first face's where the card has no top-level one.
#[must_use]
pub fn staple_type_line(staple: &HttpStaple) -> Option<&str> {
    let data = &staple.card.scryfall_data;
    data.type_line
        .as_deref()
        .or_else(|| data.card_faces.as_ref()?.first()?.type_line.as_deref())
}

/// A staple's color identity, what the Color row reads.
#[must_use]
pub fn staple_identity(staple: &HttpStaple) -> &[Color] {
    &staple.card.scryfall_data.color_identity
}

/// The Type row's chips: each of [`STAPLE_TYPES`] that at least one item has, in that fixed order.
pub fn staple_types_present<T>(
    items: &[T],
    type_line: impl Fn(&T) -> Option<&str>,
) -> Vec<CardType> {
    STAPLE_TYPES
        .into_iter()
        .filter(|card_type| {
            items
                .iter()
                .any(|item| type_line::has_type(type_line(item), *card_type))
        })
        .collect()
}

/// The Color row's chips: each of [`StapleColor::all`] that at least one item falls under, in that fixed order.
pub fn staple_colors_present<T>(items: &[T], colors: impl Fn(&T) -> &[Color]) -> Vec<StapleColor> {
    StapleColor::all()
        .into_iter()
        .filter(|chip| items.iter().any(|item| chip.matches(colors(item))))
        .collect()
}

/// The first [`LIST_SIZE`] items with `card_type` and under `color`, in the order given; `None` on either row is All, and the two rows combine.
pub fn matching_staples<T: Clone>(
    items: &[T],
    type_line: impl Fn(&T) -> Option<&str>,
    colors: impl Fn(&T) -> &[Color],
    card_type: Option<CardType>,
    color: Option<StapleColor>,
) -> Vec<T> {
    items
        .iter()
        .filter(|item| {
            card_type.is_none_or(|wanted| type_line::has_type(type_line(item), wanted))
                && color.is_none_or(|chip| chip.matches(colors(item)))
        })
        .take(LIST_SIZE)
        .cloned()
        .collect()
}
