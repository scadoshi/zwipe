//! The counts a deck can aim for: which kinds of card have one, what a count may be, and which the user turned off.

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use super::TargetRole;
use crate::serde_helpers;

/// A kind of card a deck can aim for a number of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    /// Lands.
    Lands,
    /// Mana ahead of the curve.
    Ramp,
    /// Extra cards.
    Draw,
    /// Answers to one threat.
    Removal,
    /// Answers to the whole board.
    Wipes,
}

impl From<TargetRole> for TargetKind {
    fn from(role: TargetRole) -> Self {
        match role {
            TargetRole::Ramp => Self::Ramp,
            TargetRole::Draw => Self::Draw,
            TargetRole::Removal => Self::Removal,
            TargetRole::Wipe => Self::Wipes,
        }
    }
}

/// A number of cards to aim for, 0 through [`TargetCount::MAX`]. 0 is a target like any other: the deck wants none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetCount(i32);

impl TargetCount {
    /// The highest target a deck may set. No format plays more than 100 cards.
    pub const MAX: i32 = 100;

    /// The nearest target to `stored`, for a number saved before the limits were checked.
    #[must_use]
    pub fn clamped(stored: i32) -> Self {
        Self(stored.clamp(0, Self::MAX))
    }
}

/// A target outside 0 through [`TargetCount::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("target must be between 0 and {max}", max = TargetCount::MAX)]
pub struct InvalidTargetCount;

impl TryFrom<i32> for TargetCount {
    type Error = InvalidTargetCount;

    fn try_from(count: i32) -> Result<Self, Self::Error> {
        if (0..=Self::MAX).contains(&count) {
            Ok(Self(count))
        } else {
            Err(InvalidTargetCount)
        }
    }
}

impl From<TargetCount> for i32 {
    fn from(count: TargetCount) -> Self {
        count.0
    }
}

/// The targets a deck has turned off, each kind once. On the wire and in the database it is a list of [`TargetKind`] names, and reading one skips names this build doesn't know.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize)]
pub struct TargetsOff(BTreeSet<TargetKind>);

impl TargetsOff {
    /// Whether `kind` is off.
    #[must_use]
    pub fn contains(&self, kind: TargetKind) -> bool {
        self.0.contains(&kind)
    }

    /// Whether every target is on.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Turns `kind` off when it is on, and on when it is off.
    pub fn toggle(&mut self, kind: TargetKind) {
        if !self.0.remove(&kind) {
            self.0.insert(kind);
        }
    }
}

impl FromIterator<TargetKind> for TargetsOff {
    fn from_iter<I: IntoIterator<Item = TargetKind>>(kinds: I) -> Self {
        Self(kinds.into_iter().collect())
    }
}

impl<'de> Deserialize<'de> for TargetsOff {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let kinds: Vec<TargetKind> = serde_helpers::lossy_vec(deserializer)?;
        Ok(kinds.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_is_0_through_the_limit() {
        for ok in [0, 37, TargetCount::MAX] {
            assert_eq!(TargetCount::try_from(ok).map(i32::from), Ok(ok));
        }
        for bad in [-1, TargetCount::MAX + 1] {
            assert_eq!(TargetCount::try_from(bad), Err(InvalidTargetCount), "{bad}");
        }
        assert_eq!(i32::from(TargetCount::clamped(150)), TargetCount::MAX);
    }

    #[test]
    fn reading_the_off_list_skips_unknown_names_and_repeats() {
        let off: TargetsOff =
            serde_json::from_str(r#"["wipes","planeswalkers",7,"lands","wipes"]"#).unwrap();
        assert_eq!(
            off,
            [TargetKind::Lands, TargetKind::Wipes].into_iter().collect()
        );
        assert_eq!(serde_json::to_string(&off).unwrap(), r#"["lands","wipes"]"#);
    }
}
