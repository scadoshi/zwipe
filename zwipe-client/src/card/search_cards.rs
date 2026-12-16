//! Card search with filters.

use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;
use zwipe_core::http::contracts::card::UniversesBeyond;
use zwipe_core::http::endpoints::card::SearchCards;

use crate::{ClientError, ZwipeClient};

impl ZwipeClient {
    /// Searches cards with filter criteria. A plain search serves Universes Beyond cards whatever
    /// the user's setting, which applies only to swipe suggestions.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an
    /// error status, or the reply doesn't decode.
    pub async fn search_cards(
        &self,
        card_filter: &CardQuery,
        session: &Session,
    ) -> Result<Vec<Card>, ClientError> {
        self.call(
            SearchCards(card_filter.clone(), UniversesBeyond::Show),
            Some(session),
        )
        .await
    }
}
