//! A double-faced card drawn as a card with two sides: which face each side shows, and how far
//! the card has turned to show the face up.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

/// A two-sided card turned to show face `face`: a half turn per Flip press, always the same way,
/// so repeated presses keep the card spinning and never turn it back. The face alone cannot say
/// how far the card has turned (face 0 follows face 1 on a two-faced card), so a card that
/// flips keeps its turns through [`Turn::track`]; [`Turn::new`] is a card that has not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Turn {
    /// The face showing.
    face: usize,
    /// Half turns made so far.
    turns: u32,
}

thread_local! {
    /// The turn each tracked card has reached, by the key its host gives it.
    static TURNS: RefCell<HashMap<u64, Turn>> = RefCell::new(HashMap::new());
}

impl Turn {
    /// A card turned to show `face`, as if flipped straight to it from the front.
    #[must_use]
    pub fn new(face: usize) -> Self {
        Self {
            face,
            turns: u32::try_from(face).unwrap_or(u32::MAX),
        }
    }

    /// This turn once `face` of a card with `total` faces shows: forward by the faces between,
    /// so Flip from the last face turns on to the first rather than back.
    #[must_use]
    pub fn to(self, face: usize, total: usize) -> Self {
        if face == self.face {
            return self;
        }
        let total = total.max(1);
        let from = self.face.checked_rem(total).unwrap_or(0);
        let ahead = face
            .checked_rem(total)
            .unwrap_or(0)
            .saturating_add(total)
            .saturating_sub(from)
            .checked_rem(total)
            .unwrap_or(0);
        // A face that differs by a whole number of turns still turns the card once.
        let ahead = u32::try_from(ahead.max(1)).unwrap_or(1);
        Self {
            face,
            turns: self.turns.saturating_add(ahead),
        }
    }

    /// The turn of the card `key` names at `face` of `total`: the turn it last showed, carried
    /// forward to `face`. Rendering again at the same face gives the same turn, so a host may
    /// call this on every render. Hosts name a card and where it shows, so one card on two
    /// screens with their own faces keeps a turn on each.
    pub fn track(key: impl Hash, face: usize, total: usize) -> Self {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        let key = hasher.finish();
        TURNS.with(|turns| {
            let mut turns = turns.borrow_mut();
            let turn = turns
                .get(&key)
                .map_or_else(|| Self::new(face), |last| last.to(face, total));
            turns.insert(key, turn);
            turn
        })
    }

    /// The face showing.
    #[must_use]
    pub const fn face(self) -> usize {
        self.face
    }

    /// Half turns made, each 180 degrees about the card's vertical axis.
    #[must_use]
    pub const fn half_turns(self) -> u32 {
        self.turns
    }

    /// The faces of a card with `total` faces that its two sides show, the side that faces the
    /// viewer unturned first. The side up shows the face showing; the side down shows the face a
    /// half turn on brings up, so a two-faced card's sides never change.
    #[must_use]
    pub fn sides(self, total: usize) -> [usize; 2] {
        let next = self.face.saturating_add(1).checked_rem(total).unwrap_or(0);
        if self.turns.is_multiple_of(2) {
            [self.face, next]
        } else {
            [next, self.face]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The face the viewer sees: the first side after an even number of half turns.
    fn up(turn: Turn, total: usize) -> usize {
        let [first, second] = turn.sides(total);
        if turn.half_turns().is_multiple_of(2) {
            first
        } else {
            second
        }
    }

    /// What Flip does to a face of `total`.
    fn flip(face: usize, total: usize) -> usize {
        face.saturating_add(1).checked_rem(total).unwrap_or(0)
    }

    #[test]
    fn a_flip_turns_the_card_over() {
        assert_eq!(Turn::new(0).half_turns(), 0);
        assert_eq!(Turn::new(1).half_turns(), 1);
        for face in [0, 1] {
            assert_eq!(up(Turn::new(face), 2), face, "face {face} shows");
        }
    }

    #[test]
    fn flip_never_turns_a_card_back() {
        for total in 2..=4 {
            let mut turn = Turn::new(0);
            for press in 1..=3 * total {
                let face = flip(turn.face(), total);
                let next = turn.to(face, total);
                assert_eq!(
                    next.half_turns(),
                    turn.half_turns() + 1,
                    "press {press} of a {total}-faced card turns one more half turn on"
                );
                assert_eq!(up(next, total), face, "press {press} shows face {face}");
                turn = next;
            }
        }
    }

    #[test]
    fn a_tracked_card_keeps_turning_the_way_it_began() {
        let mut face = 0;
        let mut last = Turn::track("flip-test", face, 2).half_turns();
        for _ in 0..5 {
            face = flip(face, 2);
            let turns = Turn::track("flip-test", face, 2).half_turns();
            assert_eq!(turns, last + 1);
            // A render with no press holds the turn.
            assert_eq!(Turn::track("flip-test", face, 2).half_turns(), turns);
            last = turns;
        }
    }

    #[test]
    fn a_two_faced_card_s_sides_keep_their_faces_through_every_turn() {
        let mut turn = Turn::new(0);
        for _ in 0..4 {
            assert_eq!(turn.sides(2), [0, 1], "neither side changes its image mid turn");
            turn = turn.to(flip(turn.face(), 2), 2);
        }
    }

    #[test]
    fn a_card_with_more_faces_shows_each_in_turn() {
        for face in 0..3 {
            assert_eq!(up(Turn::new(face), 3), face, "face {face} of 3");
        }
    }
}
