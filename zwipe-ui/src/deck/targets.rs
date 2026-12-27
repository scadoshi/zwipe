//! The deck page's Targets panel: how many lands, ramp, draw, removal and board wipe cards the main board holds, each against the deck's target.

use zwipe_core::domain::deck::deck_metrics::DeckMetrics;
use zwipe_core::domain::deck::{Deck, DeckProfile, TargetKind};

use super::form::CardTarget;

/// Where a count stands against its target, which picks its bar's color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Standing {
    /// Fewer than the target.
    Short,
    /// The target exactly.
    Hit,
    /// More than the target.
    Over,
}

/// One row of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetBar {
    /// What the row counts.
    pub target: CardTarget,
    /// Whether the user turned the target off, whose row is an empty track and a plain count.
    pub off: bool,
    /// The main board's copies.
    pub count: usize,
    /// The count to reach. A target of 0 is one like any other; `None` is a kind that is off, or one with no number set and no format default, whose row is an empty track and a plain count.
    pub goal: Option<usize>,
}

impl TargetBar {
    /// Where the count stands, or `None` with no target to stand against.
    #[must_use]
    pub fn standing(&self) -> Option<Standing> {
        self.goal.map(|goal| match self.count.cmp(&goal) {
            std::cmp::Ordering::Less => Standing::Short,
            std::cmp::Ordering::Equal => Standing::Hit,
            std::cmp::Ordering::Greater => Standing::Over,
        })
    }

    /// How much of the track the fill covers, in percent: all of it from the target up, so a target of 0 is always full.
    #[must_use]
    pub fn pct(&self) -> u32 {
        match self.goal {
            Some(goal) if self.count >= goal => 100,
            Some(goal) => DeckMetrics::bar_pct(self.count, goal),
            None => 0,
        }
    }
}

/// A row per target in [`CardTarget::ALL`]'s order, counting the main board by copies, a card with two roles under both. `metrics` is `None` for a deck with no cards.
#[must_use]
pub fn target_bars(profile: &DeckProfile, metrics: Option<&DeckMetrics>) -> Vec<TargetBar> {
    CardTarget::ALL
        .into_iter()
        .map(|target| {
            let (count, goal) = match target {
                CardTarget::Lands => (
                    metrics.map_or(0, |m| m.land_count),
                    profile.target(TargetKind::Lands),
                ),
                CardTarget::Role(role) => {
                    let name = role.card_role().to_short_name();
                    let count = metrics
                        .and_then(|m| m.card_role_counts.iter().find(|(role, _)| *role == name))
                        .map_or(0, |(_, count)| *count);
                    (count, profile.target(role.into()))
                }
            };
            TargetBar {
                target,
                off: profile.targets_off.contains(target.kind()),
                count,
                goal: goal.and_then(|goal| usize::try_from(i32::from(goal)).ok()),
            }
        })
        .collect()
}

/// [`target_bars`] of a deck as fetched, for a form that holds no cards of its own.
#[must_use]
pub fn deck_target_bars(deck: &Deck) -> Vec<TargetBar> {
    let metrics = DeckMetrics::from_entries(&deck.entries);
    target_bars(&deck.deck_profile, Some(&metrics))
}

/// Puts `saved`'s card targets on `held`, the profile the deck page holds, and leaves the rest of it alone.
pub fn take_targets(held: &mut DeckProfile, saved: &DeckProfile) {
    held.land_target = saved.land_target;
    held.ramp_target = saved.ramp_target;
    held.draw_target = saved.draw_target;
    held.removal_target = saved.removal_target;
    held.wipe_target = saved.wipe_target;
    held.targets_off = saved.targets_off.clone();
}

#[cfg(test)]
mod tests {
    use zwipe_core::domain::deck::{Format, TargetRole};

    use super::*;
    use crate::test_support::{card, deck, deck_profile};

    fn bar(count: usize, goal: Option<usize>) -> TargetBar {
        TargetBar {
            target: CardTarget::Lands,
            off: false,
            count,
            goal,
        }
    }

    #[test]
    fn a_bar_stands_short_hit_or_over_and_never_passes_its_track() {
        assert_eq!(bar(31, Some(37)).standing(), Some(Standing::Short));
        assert_eq!(bar(37, Some(37)).standing(), Some(Standing::Hit));
        assert_eq!(bar(40, Some(37)).standing(), Some(Standing::Over));
        assert_eq!(bar(40, None).standing(), None);
        assert_eq!(bar(40, Some(37)).pct(), 100);
        assert_eq!(bar(5, Some(10)).pct(), 50);
        assert_eq!(bar(0, Some(10)).pct(), 0);
    }

    #[test]
    fn a_target_of_zero_is_hit_at_none_and_over_past_it() {
        assert_eq!(bar(0, Some(0)).standing(), Some(Standing::Hit));
        assert_eq!(bar(0, Some(0)).pct(), 100);
        assert_eq!(bar(2, Some(0)).standing(), Some(Standing::Over));
        assert_eq!(bar(2, Some(0)).pct(), 100);
    }

    #[test]
    fn an_empty_deck_shows_its_goals_and_a_kind_with_no_number_none() {
        let mut profile = deck_profile("D");
        profile.format = Some(Format::Commander);
        profile.wipe_target = Some(0);
        let goals = |p: &DeckProfile| -> Vec<Option<usize>> {
            target_bars(p, None).iter().map(|b| b.goal).collect()
        };
        assert_eq!(
            goals(&profile),
            [Some(37), Some(10), Some(10), Some(8), Some(0)]
        );
        profile.format = Some(Format::Modern);
        profile.wipe_target = None;
        assert_eq!(goals(&profile), [Some(24), None, None, None, None]);
    }

    #[test]
    fn a_card_with_two_roles_counts_under_both_by_copies() {
        let mut both = card("Both");
        both.card_profile.card_roles = vec!["ramp".to_owned(), "draw".to_owned()];
        let mut held = deck(deck_profile("D"), vec![both]);
        let copies = usize::try_from(*held.entries[0].deck_card.quantity).unwrap();
        held.deck_profile.format = Some(Format::Commander);
        let metrics = DeckMetrics::from_entries(&held.entries);
        let counts: Vec<(CardTarget, usize)> = target_bars(&held.deck_profile, Some(&metrics))
            .iter()
            .map(|b| (b.target, b.count))
            .collect();
        assert_eq!(
            counts,
            [
                (CardTarget::Lands, 0),
                (CardTarget::Role(TargetRole::Ramp), copies),
                (CardTarget::Role(TargetRole::Draw), copies),
                (CardTarget::Role(TargetRole::Removal), 0),
                (CardTarget::Role(TargetRole::Wipe), 0),
            ]
        );
    }

    #[test]
    fn an_off_row_is_a_count_with_nothing_in_its_bar() {
        let mut saved = crate::test_support::deck_profile("Off");
        saved.land_target = Some(33);
        saved.targets_off = [zwipe_core::domain::deck::TargetKind::Lands]
            .into_iter()
            .collect();
        let mut held = crate::test_support::deck_profile("Off");
        take_targets(&mut held, &saved);
        let row = target_bars(&held, None).remove(0);
        assert!(row.off);
        assert_eq!((row.goal, row.standing(), row.pct()), (None, None, 0));
    }
}
