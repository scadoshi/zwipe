//! How a deck's own state moves card roles up or down in its swipe pile: what it is short on, and
//! what its owner has been adding and skipping today.

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use zwipe_core::domain::deck::deck_profile::DeckProfile;
use zwipe_core::domain::deck::{TargetKind, TargetRole};

use super::local_days;

/// Swipes in a deck that count toward its leans, newest first. Only cards with a role count.
pub const SWIPE_WINDOW: usize = 50;

/// Swipes a role needs before its own add rate outweighs the window's.
const LEAN_SHRINK: f64 = 10.0;

/// Missing cards at which a gap pulls with its whole share. A target of 3 is far behind in share
/// when only 2 cards are missing, so a gap under this many pulls less.
const FULL_PULL_CARDS: f64 = 6.0;

/// The size a deck builds toward when its format names none.
const DEFAULT_DECK_SIZE: u32 = 100;

/// What the main board holds, by copies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoardCounts {
    /// Every card on the main board.
    pub cards: i64,
    /// Lands of any kind.
    pub lands: i64,
    /// Copies per card role slug. A card with two roles counts under both.
    pub roles: HashMap<String, i64>,
}

/// Whether a swipe kept the card or passed on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwipeOutcome {
    /// The card went on the main board.
    Added,
    /// The card was skipped.
    Skipped,
}

/// One add or skip in a deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckSwipe {
    /// When it happened.
    pub at: DateTime<Utc>,
    /// What it did.
    pub outcome: SwipeOutcome,
    /// The card's role slugs.
    pub roles: Vec<String>,
}

/// How far a deck is behind on each kind of card it has a target for, 0 to 1: the share missing
/// from [`shortfalls`], or how hard that gap pulls from [`pulls`]. A kind that is on pace is left
/// out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shortfalls {
    /// Behind on lands.
    pub lands: f64,
    /// Behind on a card role, by slug.
    pub roles: BTreeMap<String, f64>,
}

impl Shortfalls {
    /// Whether the deck is on pace everywhere.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lands <= 0.0 && self.roles.is_empty()
    }
}

/// What `profile`'s deck is short on, holding `counts`.
///
/// Each target is paced by how full the deck is, so an empty deck is short on nothing and a deck
/// at 60 of 100 cards should hold 60% of each target.
#[must_use]
pub fn shortfalls(profile: &DeckProfile, counts: &BoardCounts) -> Shortfalls {
    let size = profile
        .format
        .and_then(|format| format.min_cards())
        .unwrap_or(DEFAULT_DECK_SIZE);
    let fullness = (count(counts.cards) / f64::from(size.max(1))).min(1.0);
    let short = |target: Option<i32>, held: i64| {
        target.map_or(0.0, |target| shortfall(target, held, fullness))
    };
    let roles = TargetRole::ALL
        .into_iter()
        .filter_map(|role| {
            let slug = role.card_role().to_string();
            let held = counts.roles.get(&slug).copied().unwrap_or(0);
            let short = short(profile.target(role.into()).map(i32::from), held);
            (short > 0.0).then_some((slug, short))
        })
        .collect();
    Shortfalls {
        lands: short(
            profile.target(TargetKind::Lands).map(i32::from),
            counts.lands,
        ),
        roles,
    }
}

/// The share of `target` missing from `held` for a deck `fullness` (0 to 1) of the way there: 0
/// at or over the pace, and 0 for a target of 0.
fn shortfall(target: i32, held: i64, fullness: f64) -> f64 {
    if target <= 0 {
        return 0.0;
    }
    let target = f64::from(target);
    ((target * fullness - count(held)) / target).clamp(0.0, 1.0)
}

/// How hard each gap in `short` pulls on the swipe pile, 0 to 1: the share missing, less when that
/// share is only a few cards. `profile` is the one `short` was measured from.
///
/// Every gap keeps some pull, so a kind in `short` is still in the result.
#[must_use]
pub fn pulls(profile: &DeckProfile, short: &Shortfalls) -> Shortfalls {
    let roles = TargetRole::ALL
        .into_iter()
        .filter_map(|role| {
            let slug = role.card_role().to_string();
            let share = short.roles.get(&slug).copied()?;
            Some((
                slug,
                pull(share, profile.target(role.into()).map(i32::from)),
            ))
        })
        .collect();
    Shortfalls {
        lands: pull(
            short.lands,
            profile.target(TargetKind::Lands).map(i32::from),
        ),
        roles,
    }
}

/// The pull of a gap of `share` of `target`: all of `share` from [`FULL_PULL_CARDS`] missing cards
/// up, and below that `share` times the square of how near the gap comes to that many.
fn pull(share: f64, target: Option<i32>) -> f64 {
    let missing = share * f64::from(target.unwrap_or(0));
    share * (missing / FULL_PULL_CARDS).clamp(0.0, 1.0).powi(2)
}

/// A card count as a float. Decks hold far fewer cards than `i32::MAX`, where it stops.
fn count(cards: i64) -> f64 {
    f64::from(i32::try_from(cards).unwrap_or(i32::MAX))
}

/// Which roles today's swipes in a deck lean toward (above 0) or away from (below 0), by slug.
///
/// Reads the last [`SWIPE_WINDOW`] of `swipes` made on `now`'s date in `zone`, UTC without one.
/// A swipe on a card with no role, such as a basic land, is left out before anything is counted. A
/// role's add rate is compared with the rate across that window, so skipping most cards lowers
/// no role by itself, and it is pulled toward 0 until the role has been swiped a few times. A role
/// in `short` never leans away. A role with no lean is left out.
#[must_use]
pub fn leans(
    mut swipes: Vec<DeckSwipe>,
    now: DateTime<Utc>,
    zone: Option<Tz>,
    short: &Shortfalls,
) -> BTreeMap<String, f64> {
    let zone = zone.unwrap_or(Tz::UTC);
    let today = local_days::local_day(now, zone);
    swipes
        .retain(|swipe| !swipe.roles.is_empty() && local_days::local_day(swipe.at, zone) == today);
    swipes.sort_by_key(|swipe| std::cmp::Reverse(swipe.at));
    swipes.truncate(SWIPE_WINDOW);

    let mut all = Tally::default();
    let mut by_role: BTreeMap<String, Tally> = BTreeMap::new();
    for swipe in swipes {
        all.count(swipe.outcome);
        for role in swipe.roles {
            by_role.entry(role).or_default().count(swipe.outcome);
        }
    }
    if all.swipes <= 0.0 {
        return BTreeMap::new();
    }
    let usual = all.added / all.swipes;
    by_role
        .into_iter()
        .filter_map(|(role, tally)| {
            let lean = (tally.added - usual * tally.swipes) / (tally.swipes + LEAN_SHRINK);
            let lean = if short.roles.contains_key(&role) {
                lean.max(0.0)
            } else {
                lean
            };
            (lean != 0.0).then_some((role, lean))
        })
        .collect()
}

/// Swipes seen and how many of them were adds.
#[derive(Debug, Default)]
struct Tally {
    swipes: f64,
    added: f64,
}

impl Tally {
    fn count(&mut self, outcome: SwipeOutcome) {
        self.swipes += 1.0;
        if outcome == SwipeOutcome::Added {
            self.added += 1.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use super::*;

    fn profile(format: &str) -> DeckProfile {
        serde_json::from_value(json!({
            "id": Uuid::nil(),
            "name": "Deck",
            "format": format,
            "user_id": Uuid::nil(),
            "card_count": 0,
        }))
        .unwrap()
    }

    fn counts(cards: i64, lands: i64, roles: &[(&str, i64)]) -> BoardCounts {
        BoardCounts {
            cards,
            lands,
            roles: roles.iter().map(|(r, n)| ((*r).to_owned(), *n)).collect(),
        }
    }

    fn near(got: f64, want: f64) {
        assert!((got - want).abs() < 1e-9, "got {got}, want {want}");
    }

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    fn swipe(time: &str, outcome: SwipeOutcome, roles: &[&str]) -> DeckSwipe {
        DeckSwipe {
            at: at(time),
            outcome,
            roles: roles.iter().map(ToString::to_string).collect(),
        }
    }

    const NOON: &str = "2026-12-25T12:00:00Z";

    #[test]
    fn an_empty_deck_is_short_on_nothing() {
        assert!(shortfalls(&profile("commander"), &BoardCounts::default()).is_empty());
    }

    #[test]
    fn a_shortfall_is_measured_against_the_pace() {
        // At 60 of 100 cards: 6 ramp, 6 draw, 4.8 removal, 1.8 wipes and 22.2 lands are on pace.
        let held = counts(
            60,
            23,
            &[("ramp", 6), ("draw", 9), ("removal", 3), ("wipe", 0)],
        );
        let short = shortfalls(&profile("commander"), &held);
        assert_eq!(
            short.roles.keys().collect::<Vec<_>>(),
            ["removal", "wipe"],
            "on pace or over is not short"
        );
        near(short.roles["removal"], 1.8 / 8.0);
        near(short.roles["wipe"], 0.6);
        near(short.lands, 0.0);
    }

    #[test]
    fn a_deck_past_its_size_is_paced_as_a_full_one() {
        let short = shortfalls(&profile("commander"), &counts(250, 27, &[("ramp", 5)]));
        near(short.roles["ramp"], 0.5);
        near(short.lands, 10.0 / 37.0);
    }

    /// Off pulls like a kind with no target at all, and leaves the other kinds' pulls as they are.
    #[test]
    fn an_off_target_pulls_nothing() {
        let held = counts(50, 5, &[]);
        let pulled = |deck: &DeckProfile| pulls(deck, &shortfalls(deck, &held));
        let mut none = profile("commander");
        none.wipe_target = Some(0);
        none.land_target = Some(0);
        let mut off = profile("commander");
        assert_ne!(pulled(&off), pulled(&none));
        off.targets_off = [TargetKind::Lands, TargetKind::Wipes].into_iter().collect();
        assert_eq!(pulled(&off), pulled(&none));
        assert_eq!(shortfalls(&off, &held), shortfalls(&none, &held));
    }

    #[test]
    fn zero_wants_none_and_empty_takes_the_default() {
        let mut deck = profile("commander");
        deck.wipe_target = Some(0);
        deck.land_target = Some(0);
        let short = shortfalls(&deck, &counts(100, 0, &[]));
        assert_eq!(
            short.roles.keys().collect::<Vec<_>>(),
            ["draw", "ramp", "removal"]
        );
        near(short.lands, 0.0);
    }

    #[test]
    fn a_60_card_deck_paces_lands_alone_until_a_role_is_set() {
        let mut deck = profile("oathbreaker");
        let held = counts(30, 6, &[]);
        let short = shortfalls(&deck, &held);
        near(short.lands, 0.25);
        assert!(short.roles.is_empty(), "{short:?}");

        deck.removal_target = Some(6);
        near(shortfalls(&deck, &held).roles["removal"], 0.5);
    }

    #[test]
    fn a_gap_of_a_few_cards_pulls_less_than_a_big_one() {
        // At 60 of 100 cards with none of either, both are 0.6 short: 6 ramp and 1.8 wipes.
        let deck = profile("commander");
        let short = shortfalls(&deck, &counts(60, 23, &[("draw", 6), ("removal", 5)]));
        near(short.roles["ramp"], short.roles["wipe"]);
        let pulls = pulls(&deck, &short);
        near(pulls.roles["ramp"], 0.6);
        near(pulls.roles["wipe"], 0.6 * 0.3 * 0.3);
    }

    #[test]
    fn nothing_missing_pulls_nothing() {
        let deck = profile("commander");
        let full = counts(
            100,
            37,
            &[("ramp", 10), ("draw", 10), ("removal", 8), ("wipe", 3)],
        );
        assert!(pulls(&deck, &shortfalls(&deck, &full)).is_empty());
        assert!(pulls(&deck, &Shortfalls::default()).is_empty());
    }

    #[test]
    fn more_missing_never_pulls_less() {
        let deck = profile("commander");
        for role in TargetRole::ALL {
            let slug = role.card_role().to_string();
            let target = i64::from(i32::from(deck.target(role.into()).unwrap()));
            let mut last = 0.0;
            for held in (0..target).rev() {
                let short = shortfalls(&deck, &counts(100, 37, &[(slug.as_str(), held)]));
                let pull = pulls(&deck, &short).roles[&slug];
                assert!(
                    pull > last && pull <= short.roles[&slug],
                    "{slug} holding {held}: {pull} after {last}"
                );
                last = pull;
            }
        }
    }

    #[test]
    fn a_big_land_gap_keeps_its_whole_pull() {
        let deck = profile("commander");
        let pull = |held: i64| {
            let short = shortfalls(&deck, &counts(100, held, &[]));
            (short.lands, pulls(&deck, &short).lands)
        };
        for held in [0, 20, 31] {
            let (share, pull) = pull(held);
            near(pull, share);
        }
        let (share, pull) = pull(34);
        near(pull, share / 4.0);
    }

    #[test]
    fn leans_compare_a_role_with_the_rest_of_the_window() {
        let mut swipes = vec![swipe(NOON, SwipeOutcome::Added, &["ramp"]); 10];
        swipes.extend(vec![swipe(NOON, SwipeOutcome::Skipped, &["wipe"]); 10]);
        let leans = leans(swipes, at(NOON), None, &Shortfalls::default());
        near(leans["ramp"], 0.25);
        near(leans["wipe"], -0.25);
    }

    #[test]
    fn skipping_everything_leans_nowhere() {
        let swipes = vec![swipe(NOON, SwipeOutcome::Skipped, &["wipe"]); 20];
        assert!(leans(swipes, at(NOON), None, &Shortfalls::default()).is_empty());
        assert!(leans(Vec::new(), at(NOON), None, &Shortfalls::default()).is_empty());
    }

    #[test]
    fn a_few_swipes_lean_less_than_many() {
        let lean = |n: usize| {
            let mut swipes = vec![swipe(NOON, SwipeOutcome::Added, &["ramp"]); n];
            swipes.extend(vec![swipe(NOON, SwipeOutcome::Skipped, &["wipe"]); n]);
            leans(swipes, at(NOON), None, &Shortfalls::default())["ramp"]
        };
        assert!(lean(2) < lean(20), "{} {}", lean(2), lean(20));
    }

    #[test]
    fn a_short_role_never_leans_away() {
        let mut swipes = vec![swipe(NOON, SwipeOutcome::Skipped, &["removal", "burn"]); 10];
        swipes.extend(vec![swipe(NOON, SwipeOutcome::Added, &["ramp"]); 10]);
        let short = Shortfalls {
            lands: 0.0,
            roles: BTreeMap::from([("removal".to_owned(), 0.2), ("ramp".to_owned(), 0.2)]),
        };
        let leans = leans(swipes, at(NOON), None, &short);
        assert!(!leans.contains_key("removal"), "{leans:?}");
        near(leans["ramp"], 0.25);
        near(leans["burn"], -0.25);
    }

    #[test]
    fn only_todays_swipes_count_in_the_viewers_zone() {
        // 04:00 UTC on the 26th is the evening of the 25th in Los Angeles, whose day began at
        // 08:00 UTC on the 25th.
        let now = at("2026-12-26T04:00:00Z");
        let zone: Tz = "America/Los_Angeles".parse().unwrap();
        let swipes = vec![
            swipe("2026-12-25T07:59:00Z", SwipeOutcome::Added, &["mill"]),
            swipe("2026-12-25T08:01:00Z", SwipeOutcome::Added, &["ramp"]),
            swipe("2026-12-26T03:59:00Z", SwipeOutcome::Skipped, &["wipe"]),
        ];
        let short = Shortfalls::default();
        let there = leans(swipes.clone(), now, Some(zone), &short);
        assert_eq!(there.keys().collect::<Vec<_>>(), ["ramp", "wipe"]);
        let utc = leans(swipes, now, None, &short);
        assert!(
            utc.is_empty(),
            "one skip is all UTC's day holds, and it leans nowhere: {utc:?}"
        );
    }

    #[test]
    fn only_the_last_50_swipes_count() {
        let mut swipes = vec![swipe("2026-12-25T10:00:00Z", SwipeOutcome::Added, &["mill"]); 30];
        swipes.extend(vec![
            swipe(
                "2026-12-25T11:00:00Z",
                SwipeOutcome::Added,
                &["ramp"]
            );
            25
        ]);
        swipes.extend(vec![
            swipe(
                "2026-12-25T11:30:00Z",
                SwipeOutcome::Skipped,
                &["wipe"]
            );
            25
        ]);
        let leans = leans(swipes, at(NOON), None, &Shortfalls::default());
        assert_eq!(leans.keys().collect::<Vec<_>>(), ["ramp", "wipe"]);
    }

    #[test]
    fn cards_with_no_role_are_left_out_of_the_window() {
        let mut swipes = vec![swipe("2026-12-25T10:00:00Z", SwipeOutcome::Added, &["ramp"]); 10];
        swipes.extend(vec![
            swipe(
                "2026-12-25T10:00:00Z",
                SwipeOutcome::Skipped,
                &["wipe"]
            );
            10
        ]);
        let short = Shortfalls::default();
        let alone = leans(swipes.clone(), at(NOON), None, &short);
        // Newer than the rest and enough to fill the window by themselves.
        swipes.extend(vec![
            swipe("2026-12-25T11:00:00Z", SwipeOutcome::Added, &[]);
            60
        ]);
        assert_eq!(leans(swipes, at(NOON), None, &short), alone);
        near(alone["ramp"], 0.25);
        near(alone["wipe"], -0.25);
    }
}
