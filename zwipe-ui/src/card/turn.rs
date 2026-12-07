//! A double-faced card drawn as a card with two sides: which face each side shows, and how far
//! the card has turned to show the face up.

/// A two-sided card turned to show face `face`: a half turn per face past the first, so a flip
/// turns the card over and a flip back turns it back the way it came. The turn follows from the
/// face alone, so every card in a list or grid turns without keeping any state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Turn {
    /// The face showing.
    face: usize,
}

impl Turn {
    /// A card turned to show `face`.
    #[must_use]
    pub const fn new(face: usize) -> Self {
        Self { face }
    }

    /// Half turns made, each 180 degrees about the card's vertical axis.
    #[must_use]
    pub fn half_turns(self) -> u32 {
        u32::try_from(self.face).unwrap_or(u32::MAX)
    }

    /// The faces of a card with `total` faces that its two sides show, the side that faces the
    /// viewer unturned first. The side up shows the face showing; the side down shows the face a
    /// half turn either way brings up, so a two-faced card's sides never change.
    #[must_use]
    pub fn sides(self, total: usize) -> [usize; 2] {
        let next = self.face.saturating_add(1).checked_rem(total).unwrap_or(0);
        if self.face.is_multiple_of(2) {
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

    #[test]
    fn a_flip_turns_the_card_over_and_a_flip_back_turns_it_back() {
        assert_eq!(Turn::new(0).half_turns(), 0);
        assert_eq!(Turn::new(1).half_turns(), 1);
        for face in [0, 1] {
            assert_eq!(up(Turn::new(face), 2), face, "face {face} shows");
        }
    }

    #[test]
    fn a_two_faced_card_s_sides_keep_their_faces_through_every_turn() {
        assert_eq!(Turn::new(0).sides(2), [0, 1]);
        assert_eq!(
            Turn::new(1).sides(2),
            [0, 1],
            "neither side changes its image mid turn"
        );
    }

    #[test]
    fn a_card_with_more_faces_shows_each_in_turn() {
        for face in 0..3 {
            assert_eq!(up(Turn::new(face), 3), face, "face {face} of 3");
        }
    }
}
