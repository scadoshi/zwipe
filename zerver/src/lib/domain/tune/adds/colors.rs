//! The colors a deck's adds stay inside.

use zwipe_core::domain::card::models::scryfall_data::colors::{Color, Colors};
use zwipe_core::domain::deck::Deck;

/// The colors an add to `deck` must stay inside, one letter each in WUBRG order: the color
/// identity of its command zone, and with nothing there, of the cards on its active boards.
/// Empty for a deck whose commanders, or whose every card, are colorless.
#[must_use]
pub fn identity(deck: &Deck) -> Vec<String> {
    if deck.command_zone_cards.is_empty() {
        let held = deck
            .entries
            .iter()
            .filter(|entry| entry.deck_card.board.is_active())
            .map(|entry| &entry.card.scryfall_data.color_identity);
        return union(held);
    }
    let commanders = deck
        .command_zone_cards
        .iter()
        .map(|card| &card.scryfall_data.color_identity);
    union(commanders)
}

/// Every color in any of `identities`, once, as its letter, in WUBRG order.
fn union<'colors>(identities: impl IntoIterator<Item = &'colors Colors>) -> Vec<String> {
    let mut found: Vec<Color> = Vec::new();
    for color in identities.into_iter().flat_map(|colors| colors.iter()) {
        if !found.contains(color) {
            found.push(*color);
        }
    }
    [
        Color::White,
        Color::Blue,
        Color::Black,
        Color::Red,
        Color::Green,
    ]
    .into_iter()
    .filter(|color| found.contains(color))
    .map(|color| color.to_short_name())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_joined_once_each_in_wubrg_order_whatever_order_they_come_in() {
        let golgari = Colors::from([Color::Green, Color::Black]);
        let orzhov = Colors::from([Color::Black, Color::White]);
        let colorless = Colors::from([]);
        assert_eq!(union([&golgari, &colorless, &orzhov]), ["W", "B", "G"]);
        assert_eq!(union([&colorless]), Vec::<String>::new());
        assert_eq!(union([]), Vec::<String>::new());
    }
}
