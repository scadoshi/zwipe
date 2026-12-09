//! The hand's fan: where each card sits on an arc for the hand's width.
//!
//! The cards share one circle's arc, the middle card upright at its top and the rest turned
//! along it. The card width follows the hand's width; under [`PHONE_WIDTH`] the cards grow to a
//! larger share of it, since a phone holds fewer.

/// The hand's width, in pixels, under which it is laid out as a phone's.
pub const PHONE_WIDTH: f64 = 600.0;

/// A card's height over its width.
const CARD_RATIO: f64 = 680.0 / 488.0;

/// One card's place in the fan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Its left edge, in pixels from the hand's left.
    pub x: f64,
    /// Its top edge, in pixels from the hand's top.
    pub y: f64,
    /// Its turn, in degrees; negative leans left.
    pub angle: f64,
}

/// The laid-out fan.
#[derive(Debug, Clone, PartialEq)]
pub struct Fan {
    /// Each card's width, in pixels.
    pub card_width: f64,
    /// The hand's height, which holds every card.
    pub height: f64,
    /// How far a lifted card rises, in pixels.
    pub lift: f64,
    /// How far a lifted card's neighbors part, in pixels.
    pub part: f64,
    /// Each card's place, left to right.
    pub places: Vec<Place>,
}

/// The fan of `count` cards across `width` pixels.
#[must_use]
pub fn fan(width: f64, count: usize) -> Fan {
    let phone = width < PHONE_WIDTH;
    let card_width = (width * if phone { 0.27 } else { 0.145 })
        .clamp(90.0, 200.0)
        .round();
    let card_height = card_width * CARD_RATIO;
    let n = u32::try_from(count).unwrap_or(u32::MAX);
    let span = width * if phone { 0.84 } else { 0.86 };
    let gaps = f64::from(n.saturating_sub(1).max(1));
    let step_px = (card_width * 0.8).min((span - card_width) / gaps);
    let radius = (if phone { 520.0 } else { 900.0_f64 }).max(width * 1.25);
    let step = step_px / radius;
    let mid = f64::from(n.saturating_sub(1)) / 2.0;
    let top = (card_width * 0.06).round() + 12.0;
    let places: Vec<Place> = (0..n)
        .map(|k| {
            let a = (f64::from(k) - mid) * step;
            Place {
                x: width / 2.0 + radius * a.sin() - card_width / 2.0,
                y: top + radius * (1.0 - a.cos()),
                angle: a.to_degrees(),
            }
        })
        .collect();
    let lowest = places.iter().map(|p| p.y).fold(top, f64::max);
    Fan {
        card_width,
        height: (lowest + card_height + 8.0).round(),
        lift: -(card_width * 0.2).round(),
        part: card_width * 0.12,
        places,
    }
}

/// How far the card at `index` moves aside while the card at `lifted` is up: away from it, less
/// the further it is. The lifted card itself, and every card with none lifted, stays.
#[must_use]
pub fn parted(fan: &Fan, index: usize, lifted: Option<usize>) -> f64 {
    let Some(lifted) = lifted else {
        return 0.0;
    };
    if index == lifted {
        return 0.0;
    }
    let distance = f64::from(u32::try_from(index.abs_diff(lifted)).unwrap_or(u32::MAX));
    let side = if index > lifted { 1.0 } else { -1.0 };
    side * fan.part / distance.sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_card_stands_upright_at_the_top_and_the_rest_lean_out() {
        let fan = fan(1392.0, 7);
        assert_eq!(fan.places.len(), 7);
        let middle = fan.places[3];
        assert!(middle.angle.abs() < 1e-9);
        assert!(fan.places[0].angle < 0.0 && fan.places[6].angle > 0.0);
        assert!(fan.places.iter().all(|p| p.y >= middle.y));
        assert!((fan.places[0].angle + fan.places[6].angle).abs() < 1e-9);
    }

    #[test]
    fn a_wide_hand_caps_its_cards_and_a_phone_takes_a_larger_share() {
        assert!((fan(1392.0, 7).card_width - 200.0).abs() < 1e-9);
        let phone = fan(358.0, 5);
        assert!((phone.card_width - 97.0).abs() < 1e-9);
        assert!(
            phone
                .places
                .iter()
                .all(|p| p.x >= 0.0 && p.x + phone.card_width <= 358.0)
        );
    }

    #[test]
    fn the_hand_is_tall_enough_for_its_lowest_card() {
        let fan = fan(1000.0, 7);
        let lowest = fan.places.iter().map(|p| p.y).fold(0.0, f64::max);
        assert!(fan.height >= lowest + fan.card_width * CARD_RATIO);
    }

    #[test]
    fn neighbors_part_from_the_lifted_card_less_the_further_they_are() {
        let fan = fan(1200.0, 7);
        assert!(parted(&fan, 2, None).abs() < 1e-9);
        assert!(parted(&fan, 3, Some(3)).abs() < 1e-9);
        assert!(parted(&fan, 4, Some(3)) > parted(&fan, 5, Some(3)));
        assert!(parted(&fan, 2, Some(3)) < 0.0);
    }

    #[test]
    fn one_card_sits_in_the_middle() {
        let fan = fan(800.0, 1);
        assert!((fan.places[0].x - (400.0 - fan.card_width / 2.0)).abs() < 1e-9);
    }
}
