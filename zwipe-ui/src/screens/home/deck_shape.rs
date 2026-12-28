//! The shape of a Recent decks row: how much room its art, name, pips and chips take, for the
//! client to remember, so the next Home's loading rows wrap and stand as the user's own did. It
//! holds lengths alone, no name or price.

use uuid::Uuid;
use zwipe_core::domain::deck::DeckProfile;

use super::LATEST_DECKS;
use crate::deck::list::identity_colors;
use crate::deck::{card_count, command_zone, count_fits, count_toward_target, price_label};

/// The most of anything a remembered row counts: a name's words, a chip's characters. A line that
/// counts more is not one.
const MOST: u8 = 100;

/// A chip of a deck's row, by the color it wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeckChip {
    /// The format.
    Format,
    /// A command zone card's name.
    Zone,
    /// The count, at a size its format allows.
    Count,
    /// The count, under or over what its format allows.
    OffCount,
    /// The price.
    Price,
}

impl DeckChip {
    /// Every chip with its letter in a [`deck_shapes_line`].
    const LETTERS: [(Self, char); 5] = [
        (Self::Format, 'f'),
        (Self::Zone, 'z'),
        (Self::Count, 'c'),
        (Self::OffCount, 'o'),
        (Self::Price, 'p'),
    ];

    /// The chip's letter.
    const fn letter(self) -> char {
        match self {
            Self::Format => 'f',
            Self::Zone => 'z',
            Self::Count => 'c',
            Self::OffCount => 'o',
            Self::Price => 'p',
        }
    }

    /// The chip whose letter is `letter`.
    fn from_letter(letter: char) -> Option<Self> {
        Self::LETTERS
            .into_iter()
            .find(|(_, own)| *own == letter)
            .map(|(chip, _)| chip)
    }
}

/// A row's shape, each part counted in what sets its room.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DeckShape {
    /// How many art crops lead the row.
    pub art: u8,
    /// How many color pips follow the name.
    pub pips: u8,
    /// Each word of the name, in characters.
    pub name: Vec<u8>,
    /// Each chip under the name, with its characters.
    pub chips: Vec<(DeckChip, u8)>,
}

impl DeckShape {
    /// The shape of `profile`'s row, its chips in the row's order.
    #[must_use]
    pub fn of(profile: &DeckProfile) -> Self {
        let count = card_count(profile);
        let counted = if count_fits(profile, count) {
            DeckChip::Count
        } else {
            DeckChip::OffCount
        };
        let format = profile.format.map(|format| chars(format.display_name()));
        let zone = [
            &profile.commander_name,
            &profile.partner_commander_name,
            &profile.background_name,
            &profile.signature_spell_name,
        ];
        let mut chips: Vec<(DeckChip, u8)> = format
            .map(|chars| (DeckChip::Format, chars))
            .into_iter()
            .collect();
        chips.extend(
            zone.into_iter()
                .flatten()
                .map(|name| (DeckChip::Zone, chars(name))),
        );
        chips.push((counted, chars(&count_toward_target(profile, count))));
        chips.extend(price_label(profile).map(|price| (DeckChip::Price, chars(&price))));
        Self {
            art: counted_len(command_zone::art(profile).len()),
            pips: counted_len(identity_colors(profile).len()),
            name: profile.name.split_whitespace().map(chars).collect(),
            chips,
        }
    }

    /// The shape as [`Self::from_part`] reads it.
    fn part(&self) -> String {
        let name: Vec<String> = self.name.iter().map(ToString::to_string).collect();
        let chips: Vec<String> = self
            .chips
            .iter()
            .map(|(chip, chars)| format!("{}{chars}", chip.letter()))
            .collect();
        format!(
            "{},{},{},{}",
            self.art,
            self.pips,
            name.join("."),
            chips.concat()
        )
    }

    /// The shape a [`Self::part`] holds.
    fn from_part(part: &str) -> Option<Self> {
        let mut fields = part.split(',');
        let art = counted(fields.next()?)?;
        let pips = counted(fields.next()?)?;
        let name = fields
            .next()?
            .split('.')
            .map(counted)
            .collect::<Option<_>>()?;
        let chips = fields
            .next()?
            .split_inclusive(|c: char| c.is_ascii_digit())
            .try_fold(Vec::new(), |mut chips: Vec<(DeckChip, String)>, piece| {
                let mut piece = piece.chars();
                let first = piece.next()?;
                if first.is_ascii_digit() {
                    chips.last_mut()?.1.push(first);
                } else {
                    chips.push((DeckChip::from_letter(first)?, piece.collect()));
                }
                Some(chips)
            })?
            .into_iter()
            .map(|(chip, chars)| Some((chip, counted(&chars)?)))
            .collect::<Option<_>>()?;
        fields.next().is_none().then_some(Self {
            art,
            pips,
            name,
            chips,
        })
    }
}

/// `text`'s characters, [`MOST`] at most.
fn chars(text: &str) -> u8 {
    counted_len(text.chars().count())
}

/// `len`, [`MOST`] at most.
fn counted_len(len: usize) -> u8 {
    u8::try_from(len).unwrap_or(MOST).min(MOST)
}

/// The count `text` holds, unless it is past [`MOST`].
fn counted(text: &str) -> Option<u8> {
    text.parse().ok().filter(|count| *count <= MOST)
}

/// The shapes of a user's Recent decks, with the user they are for, as one line for a client's
/// store.
#[must_use]
pub fn deck_shapes_line(user: Uuid, shapes: &[DeckShape]) -> String {
    let parts: Vec<String> = shapes.iter().map(DeckShape::part).collect();
    format!("{user}|{}", parts.join(";"))
}

/// The shapes a [`deck_shapes_line`] holds for `user`, or `None` when it is another user's, is not
/// one, or holds more rows than Recent decks draws.
#[must_use]
pub fn deck_shapes_from_line(line: &str, user: Uuid) -> Option<Vec<DeckShape>> {
    let (owner, parts) = line.split_once('|')?;
    if owner != user.to_string() {
        return None;
    }
    let shapes: Vec<DeckShape> = parts
        .split(';')
        .map(DeckShape::from_part)
        .collect::<Option<_>>()?;
    (shapes.len() <= LATEST_DECKS).then_some(shapes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A commander deck named `Sai Thopters`, 41 cards, with one art crop.
    fn sai() -> DeckProfile {
        serde_json::from_value(serde_json::json!({
            "id": Uuid::nil(), "name": "Sai Thopters", "user_id": Uuid::nil(),
            "commander_id": Uuid::from_u128(1), "commander_name": "Sai, Master Thopterist",
            "commander_art_url": "https://localhost/sai.jpg",
            "format": "commander", "card_count": 40, "total_price_usd": 12.5
        }))
        .expect("a deck's profile")
    }

    #[test]
    fn a_row_s_shape_counts_its_art_words_and_chips_in_the_row_s_order() {
        let shape = DeckShape::of(&sai());
        assert_eq!((shape.art, shape.name.as_slice()), (1, &[3, 8][..]));
        let kinds: Vec<DeckChip> = shape.chips.iter().map(|(chip, _)| *chip).collect();
        let row = [
            DeckChip::Format,
            DeckChip::Zone,
            DeckChip::OffCount,
            DeckChip::Price,
        ];
        assert_eq!(kinds, row);
        assert_eq!(shape.chips.get(1), Some(&(DeckChip::Zone, 22)));
    }

    #[test]
    fn shapes_read_back_for_their_user_only_and_hold_no_name() {
        let user = Uuid::from_u128(7);
        let mut bare = sai();
        bare.format = None;
        bare.commander_name = None;
        bare.commander_art_url = None;
        let shapes = vec![DeckShape::of(&sai()), DeckShape::of(&bare)];
        let line = deck_shapes_line(user, &shapes);
        assert!(!line.contains("Sai"), "{line}");
        assert_eq!(deck_shapes_from_line(&line, user), Some(shapes));
        assert_eq!(deck_shapes_from_line(&line, Uuid::from_u128(8)), None);
    }

    #[test]
    fn a_line_that_is_not_one_is_nothing() {
        let user = Uuid::from_u128(7);
        for parts in [
            "",
            "1,2,3",
            "1,2,3,x4",
            "1,2,3,f",
            "1,2,,f4",
            "1,2,3,4f",
            "1,2,3,f200",
            "1,2,3,f4,5",
            "1,2,3,f4;1,2,3,f4;1,2,3,f4;1,2,3,f4",
        ] {
            let line = format!("{user}|{parts}");
            assert_eq!(deck_shapes_from_line(&line, user), None, "{parts}");
        }
    }
}
