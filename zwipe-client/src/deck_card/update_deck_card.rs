//! Update a deck card (PATCH: idempotent, absolute quantity).
//!
//! Speaks the PATCH wire shape ([`HttpPatchDeckCard`]): `quantity` sets an
//! absolute value, so retries/replays are harmless.

use uuid::Uuid;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::deck::deck_card::DeckCard;
use zwipe_core::http::contracts::deck_card::HttpPatchDeckCard;
use zwipe_core::http::endpoints::deck::UpdateDeckCard;

use crate::{ClientError, ZwipeClient};

impl ZwipeClient {
    /// Updates a card in a deck.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status, or the reply doesn't decode.
    pub async fn update_deck_card(
        &self,
        deck_id: Uuid,
        scryfall_data_id: Uuid,
        request: &HttpPatchDeckCard,
        session: &Session,
    ) -> Result<DeckCard, ClientError> {
        self.call(
            UpdateDeckCard(deck_id, scryfall_data_id, request.clone()),
            Some(session),
        )
        .await
    }

    /// The request [`Self::update_deck_card`] sends, for a page that is closing to hand to the
    /// browser itself.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request can't be built.
    pub fn update_deck_card_request(
        &self,
        deck_id: Uuid,
        scryfall_data_id: Uuid,
        request: HttpPatchDeckCard,
        session: &Session,
    ) -> Result<reqwest::Request, ClientError> {
        let endpoint = UpdateDeckCard(deck_id, scryfall_data_id, request);
        Ok(self.request(&endpoint, Some(session))?.build()?)
    }
}
