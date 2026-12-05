//! One set's cards, open to signed-out callers.

use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;
use zwipe_core::http::endpoints::card::SearchSetCards;

use crate::{ClientError, ZwipeClient};

impl ZwipeClient {
    /// Searches the set with `code`'s cards with `query`, whose set filter is that set's name. No session is sent.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError`] when the request fails to complete, the server answers with an error status (404 for an unknown code, 422 for another set's filter), or the reply doesn't decode.
    pub async fn search_set_cards(
        &self,
        code: &str,
        query: &CardQuery,
    ) -> Result<Vec<Card>, ClientError> {
        let endpoint = SearchSetCards {
            code: code.to_owned(),
            query: query.clone(),
        };
        self.call(endpoint, None).await
    }
}
