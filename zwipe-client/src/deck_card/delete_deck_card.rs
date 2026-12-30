//! Remove a card from a deck.

use uuid::Uuid;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::http::endpoints::deck::{DeleteDeckCard, DeleteUndoneDeckCard};

use crate::{ClientError, ZwipeClient};

impl ZwipeClient {
    /// Removes cards from a deck.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status, or the reply doesn't decode.
    pub async fn delete_deck_card(
        &self,
        deck_id: Uuid,
        scryfall_data_id: Uuid,
        session: &Session,
    ) -> Result<(), ClientError> {
        self.call(DeleteDeckCard(deck_id, scryfall_data_id), Some(session))
            .await
    }

    /// The request [`Self::delete_deck_card`] sends, for a page that is closing to hand to the
    /// browser itself.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request can't be built.
    pub fn delete_deck_card_request(
        &self,
        deck_id: Uuid,
        scryfall_data_id: Uuid,
        session: &Session,
    ) -> Result<reqwest::Request, ClientError> {
        let endpoint = DeleteDeckCard(deck_id, scryfall_data_id);
        Ok(self.request(&endpoint, Some(session))?.build()?)
    }

    /// Takes back a card whose add an undo reverses: the delete without the
    /// removal suppression [`delete_deck_card`](Self::delete_deck_card)
    /// leaves, so the card can come back in the deck's swipe pile.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status, or the reply doesn't decode.
    pub async fn delete_undone_deck_card(
        &self,
        deck_id: Uuid,
        scryfall_data_id: Uuid,
        session: &Session,
    ) -> Result<(), ClientError> {
        self.call(
            DeleteUndoneDeckCard(deck_id, scryfall_data_id),
            Some(session),
        )
        .await
    }

    /// The request [`Self::delete_undone_deck_card`] sends, for a page that is closing to hand to the
    /// browser itself.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request can't be built.
    pub fn delete_undone_deck_card_request(
        &self,
        deck_id: Uuid,
        scryfall_data_id: Uuid,
        session: &Session,
    ) -> Result<reqwest::Request, ClientError> {
        let endpoint = DeleteUndoneDeckCard(deck_id, scryfall_data_id);
        Ok(self.request(&endpoint, Some(session))?.build()?)
    }
}
