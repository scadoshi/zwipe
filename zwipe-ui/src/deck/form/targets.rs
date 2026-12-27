//! The deck form's card targets: how many lands, ramp, draw, removal and board wipe cards the deck aims for. Each is the user's own number, or unset, which falls back to the format's usual count.

use zwipe_core::domain::deck::deck_profile::{MAX_LAND_TARGET, MAX_ROLE_TARGET};
use zwipe_core::domain::deck::{Format, TargetKind, TargetRole, TargetsOff};

use super::Step;

/// A count the user can set on the deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardTarget {
    /// Lands.
    Lands,
    /// Cards with this role.
    Role(TargetRole),
}

impl CardTarget {
    /// Every target, in the order the form lists them.
    pub const ALL: [Self; 5] = [
        Self::Lands,
        Self::Role(TargetRole::Ramp),
        Self::Role(TargetRole::Draw),
        Self::Role(TargetRole::Removal),
        Self::Role(TargetRole::Wipe),
    ];

    /// The target's name beside its stepper and in the field's summary.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Lands => "Lands",
            Self::Role(TargetRole::Ramp) => "Ramp",
            Self::Role(TargetRole::Draw) => "Draw",
            Self::Role(TargetRole::Removal) => "Removal",
            Self::Role(TargetRole::Wipe) => "Wipes",
        }
    }

    /// The kind of card this counts, as the deck stores it when the target is off.
    #[must_use]
    pub fn kind(self) -> TargetKind {
        match self {
            Self::Lands => TargetKind::Lands,
            Self::Role(role) => role.into(),
        }
    }

    /// `format`'s usual count, or `None` with no format or one that has no usual count for this.
    #[must_use]
    pub fn default_count(self, format: Option<Format>) -> Option<i32> {
        let format = format?;
        match self {
            Self::Lands => format.default_land_target(),
            Self::Role(role) => format.default_role_target(role),
        }
    }

    /// The most the server takes.
    #[must_use]
    pub fn max(self) -> i32 {
        match self {
            Self::Lands => MAX_LAND_TARGET,
            Self::Role(_) => MAX_ROLE_TARGET,
        }
    }

    /// The target after pressing a stepper button. An unset target steps from the format's usual count as a set one would; with no usual count either button lands on 0. It stays within 0 and [`CardTarget::max`].
    #[must_use]
    pub fn step(self, current: Option<i32>, format: Option<Format>, step: Step) -> i32 {
        let Some(count) = current.or_else(|| self.default_count(format)) else {
            return 0;
        };
        match step {
            Step::Down => count.saturating_sub(1).max(0),
            Step::Up => count.saturating_add(1).min(self.max()),
        }
    }

    /// The target after the format changes from `old` to `new`. A target still at `old`'s usual count takes `new`'s, and goes unset where `new` has none. A target the user set to another number, an unset one, and any target when the format is cleared stay as they are.
    #[must_use]
    pub fn follow_format(
        self,
        current: Option<i32>,
        old: Option<Format>,
        new: Option<Format>,
    ) -> Option<i32> {
        if new.is_some() && current.is_some() && current == self.default_count(old) {
            self.default_count(new)
        } else {
            current
        }
    }
}

/// The deck's own number for each of [`CardTarget::ALL`], in that order.
pub type TargetCounts = [Option<i32>; CardTarget::ALL.len()];

/// What the card targets drawer edits: every number, and which targets are off.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TargetPicks {
    /// Each target's own number, kept while it is off.
    pub counts: TargetCounts,
    /// The targets turned off.
    pub off: TargetsOff,
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAMP: CardTarget = CardTarget::Role(TargetRole::Ramp);
    const WIPES: CardTarget = CardTarget::Role(TargetRole::Wipe);

    #[test]
    fn the_targets_list_in_order_with_their_defaults() {
        let commander: Vec<_> = CardTarget::ALL
            .iter()
            .map(|t| (t.name(), t.default_count(Some(Format::Commander))))
            .collect();
        assert_eq!(
            commander,
            [
                ("Lands", Some(37)),
                ("Ramp", Some(10)),
                ("Draw", Some(10)),
                ("Removal", Some(8)),
                ("Wipes", Some(3)),
            ]
        );
        assert_eq!(
            CardTarget::ALL.map(|t| t.default_count(Some(Format::Modern))),
            [Some(24), None, None, None, None],
            "a 60-card format only has a usual land count"
        );
        assert_eq!(CardTarget::ALL.map(|t| t.default_count(None)), [None; 5]);
    }

    #[test]
    fn a_step_starts_from_the_usual_count_and_stays_in_range() {
        let commander = Some(Format::Commander);
        assert_eq!(RAMP.step(None, commander, Step::Up), 11);
        assert_eq!(WIPES.step(None, commander, Step::Down), 2);
        assert_eq!(RAMP.step(Some(4), commander, Step::Up), 5);
        assert_eq!(RAMP.step(Some(0), commander, Step::Down), 0);
        assert_eq!(
            RAMP.step(Some(MAX_ROLE_TARGET), commander, Step::Up),
            MAX_ROLE_TARGET
        );
        assert_eq!(
            CardTarget::Lands.step(Some(MAX_LAND_TARGET), None, Step::Up),
            MAX_LAND_TARGET
        );
        for step in [Step::Down, Step::Up] {
            assert_eq!(
                RAMP.step(None, Some(Format::Modern), step),
                0,
                "with no usual count, {step:?} starts at 0"
            );
        }
    }

    #[test]
    fn a_target_at_the_usual_count_follows_the_format() {
        let commander = Some(Format::Commander);
        let modern = Some(Format::Modern);
        assert_eq!(
            CardTarget::Lands.follow_format(Some(37), commander, modern),
            Some(24)
        );
        assert_eq!(
            RAMP.follow_format(Some(10), commander, modern),
            None,
            "Modern has no usual ramp count"
        );
        assert_eq!(
            RAMP.follow_format(Some(12), commander, modern),
            Some(12),
            "the user's own number stays"
        );
        assert_eq!(RAMP.follow_format(Some(0), commander, modern), Some(0));
        assert_eq!(RAMP.follow_format(None, commander, modern), None);
        assert_eq!(
            RAMP.follow_format(None, modern, commander),
            None,
            "unset stays unset, and reads as Commander's 10"
        );
        assert_eq!(
            RAMP.follow_format(Some(10), commander, None),
            Some(10),
            "clearing the format keeps it"
        );
        assert_eq!(
            RAMP.follow_format(Some(10), None, commander),
            Some(10),
            "with no format before, nothing was a default"
        );
    }
}
