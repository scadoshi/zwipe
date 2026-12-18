//! A double-faced card drawn as a card with two sides: which face each side shows, and how far
//! the card has turned to show the face up.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use zwipe_core::domain::card::scryfall_data::ScryfallData;

/// The layout of the Kamigawa flip cards, which print both halves on one image, the second
/// upside down.
const FLIP_LAYOUT: &str = "flip";

/// Whether `card` is a flip card (Bushi Tenderfoot // Kenzo the Hardhearted): one image that
/// Flip turns upside down in place, and back, rather than spinning to a back face.
#[must_use]
pub fn is_flip_layout(card: &ScryfallData) -> bool {
    card.layout == FLIP_LAYOUT
}

/// How many faces Flip turns `card` through: a flip card's two halves, else the faces with an
/// image each ([`ScryfallData::face_count`]).
#[must_use]
pub fn turn_faces(card: &ScryfallData) -> usize {
    if is_flip_layout(card) {
        card.card_faces
            .as_ref()
            .map_or(1, |faces| faces.len().max(1))
    } else {
        card.face_count()
    }
}

/// Whether `card` shows upside down at `face`: a flip card on its second half.
#[must_use]
pub fn upside_down(card: &ScryfallData, face: usize) -> bool {
    is_flip_layout(card) && face == 1
}

/// The class an element that turns a flip card in place wears.
pub const UPSIDE_CLASS: &str = "flip-spin";

/// The in-place turn of the flip card `card` at `face`, as the `rotate` its turning element
/// wears, or `None` for any other card. `key` names the card and where it shows, as
/// [`Turn::track`] keys do: each Flip adds another clockwise half turn (180 to 360 and on), so
/// the card never turns back the other way.
#[must_use]
pub fn upside_rotate(key: impl Hash, card: &ScryfallData, face: usize) -> Option<String> {
    is_flip_layout(card).then(|| {
        let turn = Turn::track(key, face.min(1), 2);
        let degrees = u64::from(turn.half_turns()).saturating_mul(180);
        format!("rotate: {degrees}deg;")
    })
}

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

    /// The fixture card in `layout`, its two faces sharing one image when `one_image`, as a flip
    /// card's do, else each with its own.
    fn faced(layout: &str, one_image: bool) -> ScryfallData {
        let mut card: serde_json::Value =
            serde_json::from_str(include_str!("../test_support/card.json"))
                .expect("the fixture parses");
        let sd = card.get_mut("scryfall_data").expect("its data");
        let face_image = if one_image {
            serde_json::Value::Null
        } else {
            sd["image_uris"].clone()
        };
        if !one_image {
            sd["image_uris"] = serde_json::Value::Null;
        }
        sd["oracle_text"] = serde_json::Value::Null;
        sd["layout"] = serde_json::json!(layout);
        sd["card_faces"] = serde_json::json!([
            { "object": "card_face", "name": "Bushi Tenderfoot", "mana_cost": "{W}",
              "type_line": "Creature", "oracle_text": "", "image_uris": face_image },
            { "object": "card_face", "name": "Kenzo the Hardhearted", "mana_cost": "",
              "type_line": "Legendary Creature", "oracle_text": "", "image_uris": face_image }
        ]);
        serde_json::from_value(sd.clone()).expect("the faced card parses")
    }

    #[test]
    fn a_flip_card_turns_through_its_halves_upside_down_in_place() {
        let bushi = faced("flip", true);
        assert!(is_flip_layout(&bushi));
        assert_eq!(turn_faces(&bushi), 2);
        let key = "bushi-test";
        assert_eq!(
            upside_rotate(key, &bushi, 0).as_deref(),
            Some("rotate: 0deg;")
        );
        assert_eq!(
            upside_rotate(key, &bushi, 1).as_deref(),
            Some("rotate: 180deg;")
        );
        assert_eq!(
            upside_rotate(key, &bushi, 0).as_deref(),
            Some("rotate: 360deg;"),
            "back upright by another clockwise half turn, never turning back"
        );
        assert_eq!(
            upside_rotate(key, &bushi, 0).as_deref(),
            Some("rotate: 360deg;")
        );
        assert!(upside_down(&bushi, flip(0, turn_faces(&bushi))));
        assert!(!upside_down(&bushi, flip(1, turn_faces(&bushi))));
    }

    #[test]
    fn a_double_faced_card_spins_and_never_turns_upside_down() {
        let delver = faced("transform", false);
        assert!(!is_flip_layout(&delver));
        assert_eq!(turn_faces(&delver), delver.face_count());
        assert_eq!(turn_faces(&delver), 2);
        assert_eq!(upside_rotate("delver-test", &delver, 1), None);
        assert!(!upside_down(&delver, 1));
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
            assert_eq!(
                turn.sides(2),
                [0, 1],
                "neither side changes its image mid turn"
            );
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
