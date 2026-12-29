//! Which of a deck's cards a proposal is asked about: a keep score for each card from how the
//! commander's other decks play it, and the shortlist of the cards least kept.

use zwipe_core::domain::deck::TargetKind;

use crate::domain::tune::brief::{Brief, BriefCard, TargetSource};
use crate::domain::tune::{abilities, text};

/// Fewest decks behind a commander for its cards to be ranked. Under it the whole deck is read.
pub const THIN_DECKS: u64 = 500;

/// Fewest decks that could have played a card for it to be ranked. Under it the card is too new
/// to know.
pub const MIN_CARD_DECKS: u64 = 200;

/// How much a card's synergy counts against its play rate in its keep score.
pub const SYNERGY_WEIGHT: f64 = 2.0;

/// The share of the deck's ranked cards, from the best kept down, that may be protected.
pub const PROTECT_TOP: f64 = 0.40;

/// The least keep score a protected card has.
pub const PROTECT_SCORE: f64 = 0.60;

/// The play rate from which a card is protected whatever its synergy.
pub const STAPLE_RATE: f64 = 0.75;

/// Unknown cards take at most one place in this many of a shortlist.
pub const UNKNOWN_SHARE: usize = 3;

/// The places unknown cards may always take, when there are that many.
const UNKNOWN_FLOOR: usize = 5;

/// How many cards a proposal is asked about.
pub const SIZE: usize = 25;

/// How many more cards a refill is asked about.
pub const REFILL_WIDENS_BY: usize = 10;

/// Most lands a deck over its player's land target adds to a shortlist.
pub const MOST_LANDS: usize = 3;

/// The roles with a target, as a card's role slug and the target's kind.
const ROLE_TARGETS: [(&str, TargetKind); 4] = [
    ("ramp", TargetKind::Ramp),
    ("draw", TargetKind::Draw),
    ("removal", TargetKind::Removal),
    ("wipe", TargetKind::Wipes),
];

/// How a card stands with the players of its deck's commander.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Among the best kept, or a staple: never a candidate.
    Protected,
    /// Has play data and isn't protected.
    Ranked,
    /// No play data, or too new for it to mean anything. Unknown is not weak.
    Unknown,
    /// A land, which is never shortlisted by its score.
    Land,
}

/// One card's standing.
#[derive(Debug, Clone, PartialEq)]
pub struct Standing<'brief> {
    /// The card.
    pub card: &'brief BriefCard,
    /// Its play rate plus [`SYNERGY_WEIGHT`] times its synergy, where its play data counts.
    pub score: Option<f64>,
    /// Its class.
    pub class: Class,
}

/// Each card's standing, in the deck's order, or `None` when fewer than [`THIN_DECKS`] decks
/// stand behind the commander.
///
/// A card is ranked when at least [`MIN_CARD_DECKS`] decks could have played it. Of the ranked
/// nonland cards, the top [`PROTECT_TOP`] by score are protected when they score at least
/// [`PROTECT_SCORE`], and so is any played in [`STAPLE_RATE`] of the commander's decks.
#[must_use]
pub fn standings(brief: &Brief) -> Option<Vec<Standing<'_>>> {
    if brief.commander_decks < THIN_DECKS {
        return None;
    }
    let mut standings: Vec<(Standing<'_>, Option<f64>)> = brief
        .cards
        .iter()
        .map(|card| {
            let known = card
                .play
                .filter(|play| play.potential_decks >= MIN_CARD_DECKS);
            let rate = known.map(|play| ratio(play.num_decks, play.potential_decks));
            let score = known
                .zip(rate)
                .map(|(play, rate)| rate + SYNERGY_WEIGHT * play.synergy);
            let class = if is_land(card) {
                Class::Land
            } else if score.is_some() {
                Class::Ranked
            } else {
                Class::Unknown
            };
            (Standing { card, score, class }, rate)
        })
        .collect();

    let mut ranked: Vec<usize> = (0..standings.len())
        .filter(|at| {
            standings
                .get(*at)
                .is_some_and(|(standing, _)| standing.class == Class::Ranked)
        })
        .collect();
    let score_at = |standings: &[(Standing<'_>, Option<f64>)], at: usize| {
        standings
            .get(at)
            .and_then(|(standing, _)| standing.score)
            .unwrap_or(0.0)
    };
    ranked.sort_by(|a, b| score_at(&standings, *b).total_cmp(&score_at(&standings, *a)));
    let top = share_of(ranked.len(), PROTECT_TOP);
    for (place, at) in ranked.into_iter().enumerate() {
        let Some((standing, rate)) = standings.get_mut(at) else {
            continue;
        };
        let high = place < top && standing.score.is_some_and(|score| score >= PROTECT_SCORE);
        if high || rate.is_some_and(|rate| rate >= STAPLE_RATE) {
            standing.class = Class::Protected;
        }
    }
    Some(
        standings
            .into_iter()
            .map(|(standing, _)| standing)
            .collect(),
    )
}

/// The cards a proposal is asked about, by name in the order it sees them, or `None` when the
/// commander's play data is too thin to rank by. Never a protected card, a basic land or one of
/// `hard`: the cards the code already found the commander's own use for.
///
/// In order: the `size` ranked cards least kept, where a ranked card in a role over a target the
/// player set comes in ahead of the rest; then lands, only for a deck over a land target the
/// player set, the least kept nonbasic ones, as many as it is over and [`MOST_LANDS`] at most;
/// then unknown cards, at most one place in [`UNKNOWN_SHARE`], first those in a role the deck is
/// over its number for, then by mana value from the top.
#[must_use]
pub fn shortlist(brief: &Brief, size: usize, hard: &[&str]) -> Option<Vec<String>> {
    let standings = standings(brief)?;
    let free = |standing: &&Standing<'_>| !hard.contains(&standing.card.name.as_str());
    let by_score = |a: &&Standing<'_>, b: &&Standing<'_>| {
        a.score
            .unwrap_or(0.0)
            .total_cmp(&b.score.unwrap_or(0.0))
            .then_with(|| a.card.name.cmp(&b.card.name))
    };
    let mut ranked: Vec<&Standing<'_>> = standings
        .iter()
        .filter(|standing| standing.class == Class::Ranked)
        .filter(free)
        .collect();
    ranked.sort_by(by_score);
    let mut unknown: Vec<&Standing<'_>> = standings
        .iter()
        .filter(|standing| standing.class == Class::Unknown)
        .filter(free)
        .collect();
    unknown.sort_by(|a, b| {
        let key = |standing: &Standing<'_>| !over(standing.card, brief, Whose::Anyone);
        key(a)
            .cmp(&key(b))
            .then(b.card.mana_value.total_cmp(&a.card.mana_value))
            .then_with(|| a.card.name.cmp(&b.card.name))
    });

    let (set_by_player, rest): (Vec<&Standing<'_>>, Vec<&Standing<'_>>) = ranked
        .into_iter()
        .partition(|standing| over(standing.card, brief, Whose::Player));
    let (set_by_player, spilled): (Vec<_>, Vec<_>) = set_by_player
        .into_iter()
        .enumerate()
        .partition(|(place, _)| *place < size);
    let set_by_player: Vec<&Standing<'_>> = set_by_player.into_iter().map(|(_, s)| s).collect();
    // The ranked cards past the player's own are filled from in score order, the spilled ones
    // among them.
    let mut rest: Vec<&Standing<'_>> = rest
        .into_iter()
        .chain(spilled.into_iter().map(|(_, standing)| standing))
        .collect();
    rest.sort_by(by_score);
    let left = size.saturating_sub(set_by_player.len());
    let unknown_places = unknown
        .len()
        .min(UNKNOWN_FLOOR.max(size.checked_div(UNKNOWN_SHARE).unwrap_or(0)))
        .min(left);
    let mut low: Vec<&Standing<'_>> = set_by_player
        .into_iter()
        .chain(rest.into_iter().take(left.saturating_sub(unknown_places)))
        .collect();
    low.sort_by(by_score);

    let mut picked: Vec<String> = low
        .iter()
        .map(|standing| standing.card.name.clone())
        .collect();
    if let Some(lands) = brief.target(TargetKind::Lands)
        && lands.source == TargetSource::Player
        && let Some(extra) = surplus(lands.have, lands.target)
    {
        let mut spare: Vec<&Standing<'_>> = standings
            .iter()
            .filter(|standing| standing.class == Class::Land && standing.score.is_some())
            .filter(|standing| !standing.card.type_line.starts_with("Basic"))
            .collect();
        spare.sort_by(|a, b| a.score.unwrap_or(0.0).total_cmp(&b.score.unwrap_or(0.0)));
        picked.extend(
            spare
                .into_iter()
                .take(extra.min(MOST_LANDS))
                .map(|standing| standing.card.name.clone()),
        );
    }
    picked.extend(
        unknown
            .into_iter()
            .take(unknown_places)
            .map(|standing| standing.card.name.clone()),
    );
    Some(picked)
}

/// The cards a proposal about the deck in `brief` is asked about, `size` of them before any
/// lands and unknown cards join, as [`shortlist`] orders them. A card whose line carries a
/// commander ability fact is never one. `None` when the commander's play data is too thin, and
/// the whole deck is read.
#[must_use]
pub fn candidates(brief: &Brief, size: usize) -> Option<Vec<String>> {
    let commanders = abilities::commander_abilities(brief);
    let hard: Vec<&str> = brief
        .cards
        .iter()
        .filter(|card| !abilities::ability_facts(&card.name, &card.text, &commanders).is_empty())
        .map(|card| card.name.as_str())
        .collect();
    shortlist(brief, size, &hard)
}

/// Whose target a count is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whose {
    /// A target the player set.
    Player,
    /// The player's or the format's.
    Anyone,
}

/// Whether `card` has a role the deck has more of than its target, of `whose` setting.
fn over(card: &BriefCard, brief: &Brief, whose: Whose) -> bool {
    ROLE_TARGETS.iter().any(|(role, kind)| {
        card.roles.iter().any(|mine| mine == role)
            && brief.target(*kind).is_some_and(|target| {
                surplus(target.have, target.target).is_some()
                    && (whose == Whose::Anyone || target.source == TargetSource::Player)
            })
    })
}

/// How many more than `target` a deck with `have` holds, when it holds more.
fn surplus(have: usize, target: i32) -> Option<usize> {
    let target = usize::try_from(target).unwrap_or(0);
    have.checked_sub(target).filter(|extra| *extra > 0)
}

/// Whether the card is a land on its front face.
fn is_land(card: &BriefCard) -> bool {
    text::is_land(text::front(&card.type_line))
}

/// `part` of `whole` as a fraction. Deck counts are far below where a float loses whole
/// numbers.
#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "deck counts are in the tens of thousands, which a float holds exactly"
)]
fn ratio(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        return 0.0;
    }
    part as f64 / whole as f64
}

/// `share` of `count`, rounded down.
#[expect(
    clippy::as_conversions,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a deck's card count times a share between 0 and 1, rounded down"
)]
fn share_of(count: usize, share: f64) -> usize {
    (count as f64 * share) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tune::brief::tests::{
        fixture_brief, fixture_shortlist, ranked_fixture_brief,
    };

    #[test]
    fn the_shortlists_are_the_prototypes_card_for_card() {
        for name in ["isshin", "themberchaud", "namor"] {
            let brief = ranked_fixture_brief(name);
            let proto = fixture_shortlist(name);
            assert_eq!(
                candidates(&brief, SIZE).unwrap(),
                proto.candidates,
                "{name}"
            );
            assert_eq!(
                candidates(&brief, SIZE.saturating_add(REFILL_WIDENS_BY)).unwrap(),
                proto.wider,
                "{name}, widened for a refill"
            );
            for hard in &proto.hard {
                assert!(!proto.wider.contains(hard), "{name}: {hard}");
            }
        }
    }

    #[test]
    fn a_commander_with_thin_play_data_has_no_shortlist() {
        let brief = fixture_brief("isshin");
        assert_eq!(candidates(&brief, SIZE), None, "no play data at all");
        let mut thin = ranked_fixture_brief("isshin");
        thin.commander_decks = THIN_DECKS.saturating_sub(1);
        assert_eq!(candidates(&thin, SIZE), None);
        thin.commander_decks = THIN_DECKS;
        assert!(candidates(&thin, SIZE).is_some());
    }

    #[test]
    fn a_card_the_caller_holds_back_is_never_a_candidate() {
        let brief = ranked_fixture_brief("isshin");
        let open = shortlist(&brief, SIZE, &[]).unwrap();
        let held = open[0].as_str();
        let without = shortlist(&brief, SIZE, &[held]).unwrap();
        assert!(!without.iter().any(|name| name == held), "{held}");
    }
}
