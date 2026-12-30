//! Add a card to a deck.

use uuid::Uuid;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::deck::deck_card::DeckCard;
use zwipe_core::http::contracts::deck_card::HttpCreateDeckCard;
use zwipe_core::http::endpoints::deck::CreateDeckCard;

use crate::{ClientError, ZwipeClient};

impl ZwipeClient {
    /// Adds cards to a deck.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status, or the reply doesn't decode.
    pub async fn create_deck_card(
        &self,
        deck_id: Uuid,
        request: &HttpCreateDeckCard,
        session: &Session,
    ) -> Result<DeckCard, ClientError> {
        self.call(CreateDeckCard(deck_id, request.clone()), Some(session))
            .await
    }

    /// The request [`Self::create_deck_card`] sends, for a page that is closing to hand to the
    /// browser itself.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request can't be built.
    pub fn create_deck_card_request(
        &self,
        deck_id: Uuid,
        request: HttpCreateDeckCard,
        session: &Session,
    ) -> Result<reqwest::Request, ClientError> {
        let endpoint = CreateDeckCard(deck_id, request);
        Ok(self.request(&endpoint, Some(session))?.build()?)
    }
}
