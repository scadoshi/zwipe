//! The card keys every card answers on the web, wherever it shows: `p` Printings, Shift+P Send
//! to, `i` the image, `v` the other face (or a meld half's Meld) and `d` its details
//! ([`CardReadKey`]). Each screen finds the card the keys act on (the one the keyboard moved to,
//! else the hovered one) and where its overlays live; [`CardKeys::press`] does the rest, the same
//! on every screen. Signed out, Send to goes to Create account and comes back to the card's Send
//! to, as the card page's does.

use components::{MeldSource, MeldToggle, SendTo, next_card_face};
use dioxus::prelude::*;
use dioxus::router::Navigator;
use uuid::Uuid;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::scryfall_data::ScryfallData;
use zwipe_core::domain::card::slug::card_slug;
use zwipe_ui::screens::card_lookup::Ask;
use zwipe_ui::shortcuts::CardReadKey;

use crate::inbound::router::Route;
use crate::inbound::session::return_to;

/// Where a screen's card keys land. Copy, so every key handler holds its own.
#[derive(Clone, Copy)]
pub(crate) struct CardKeys {
    /// Opens the card's Printings.
    pub(crate) printings: Callback<Card>,
    /// Shows the card's image up close, on a face.
    pub(crate) image: Callback<(ScryfallData, usize)>,
    /// Turns the card with this Scryfall id to a face.
    pub(crate) turn: Callback<(Uuid, usize)>,
    /// Opens or closes the details of the card with this Scryfall id.
    pub(crate) details: Callback<Uuid>,
    /// The screen's Send to, where it has one.
    pub(crate) send_to: Option<SendTo>,
    /// The meld halves' Meld toggles, where the screen keeps them.
    pub(crate) melds: Option<MeldSource>,
    /// Moves to Create account for Send to signed out.
    pub(crate) navigator: Navigator,
}

impl CardKeys {
    /// Does what `key` does to `card`, which shows face `face`.
    pub(crate) fn press(self, key: CardReadKey, card: Card, face: usize) {
        let id = card.scryfall_data.id;
        match key {
            CardReadKey::Printings => self.printings.call(card),
            CardReadKey::SendTo => self.send(card),
            CardReadKey::Image => self.image.call((card.scryfall_data, face)),
            CardReadKey::Flip => {
                if let Some(next) = next_card_face(&card, face) {
                    self.turn.call((id, next));
                } else if card.scryfall_data.meld().is_some() {
                    MeldToggle::of(&card.scryfall_data, self.melds).toggle();
                }
            }
            CardReadKey::Details => self.details.call(id),
        }
    }

    /// Opens Send to for `card` ([`send_card`]), where the screen has a Send to.
    fn send(self, card: Card) {
        if let Some(send_to) = self.send_to {
            send_card(send_to, self.navigator, card);
        }
    }
}

/// Opens `send_to` for `card`, or signed out goes to Create account, remembering the card's page
/// with Send to asked for, so the sign-up comes back to it.
pub(crate) fn send_card(send_to: SendTo, navigator: Navigator, card: Card) {
    if send_to.offered() {
        send_to.open_for(card);
        return;
    }
    if let Some(back) = send_to_route(&card) {
        return_to::remember(&back);
    }
    navigator.push(Route::Register {});
}

/// The card page of `card`'s printing with its Send to asked for, which a sign-up returns to.
fn send_to_route(card: &Card) -> Option<Route> {
    let slug = card_slug(&card.scryfall_data.name)?;
    Some(Route::CardPrinting {
        slug: slug.to_string(),
        id: card.scryfall_data.id,
        open: Some(Ask::SendTo),
        printing: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_to_signed_out_comes_back_to_the_card_s_send_to() {
        let mut card: Card = serde_json::from_str(include_str!(
            "../../../../../zwipe-ui/src/test_support/card.json"
        ))
        .expect("the fixture card parses");
        card.scryfall_data.name = "Sol Ring".to_owned();
        let id = card.scryfall_data.id;
        assert_eq!(
            send_to_route(&card),
            Some(Route::CardPrinting {
                slug: "sol-ring".to_owned(),
                id,
                open: Some(Ask::SendTo),
                printing: None,
            })
        );
    }
}
