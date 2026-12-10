//! One set's most played card, open to signed-out callers.

use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardSortKey;
use zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder;
use zwipe_core::domain::card::search_card::card_filter::error::InvalidCardCriteria;
use zwipe_core::domain::card::search_card::card_filter::query::CardQuery;
use zwipe_core::domain::card::set_catalog::CatalogSet;

use crate::{ClientError, ZwipeClient};

/// The search for `set`'s one most played card: its cards by EDHREC rank, the first only.
fn top_card_query(set: &CatalogSet) -> Result<CardQuery, InvalidCardCriteria> {
    let mut builder = CardQueryBuilder::default();
    builder
        .set_set_equals_any([set.name.as_str()])
        .set_sort(CardSortKey::EdhrecRank)
        .set_limit(1);
    builder.build()
}

impl ZwipeClient {
    /// Fetches `set`'s most played card by EDHREC rank, `None` when the set has no card. No
    /// session is sent.
    ///
    /// # Errors
    ///
    /// Returns a [`ClientError::BadRequest`] when the search for the set does not build, and
    /// otherwise what [`ZwipeClient::search_set_cards`] returns.
    pub async fn fetch_set_top_card(&self, set: &CatalogSet) -> Result<Option<Card>, ClientError> {
        let query = top_card_query(set).map_err(|e| ClientError::BadRequest(e.to_string()))?;
        let cards = self.search_set_cards(&set.code, &query).await?;
        Ok(cards.into_iter().next())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_card_search_builds_for_a_named_set() {
        let set = CatalogSet {
            code: "dsk".to_owned(),
            name: "Duskmourn: House of Horror".to_owned(),
            set_type: "expansion".to_owned(),
            released_at: None,
            card_count: 10,
            icon_svg_uri: String::new(),
            parent_set_code: None,
            digital: false,
            previewing: false,
        };
        let query = top_card_query(&set);
        assert!(query.is_ok(), "{query:?}");
    }
}
