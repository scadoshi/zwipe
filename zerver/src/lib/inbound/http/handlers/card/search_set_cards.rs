//! The public handler for one set's cards: the set page's grid and swipe pile, signed out included.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use zwipe_core::domain::card::Card;
use zwipe_core::domain::card::search_card::card_filter::CardQuery;

use crate::domain::card::models::search_card::error::SearchSetCardsError;
use crate::domain::card::ports::CardService;
use crate::inbound::http::{ApiError, AppState, To500};

impl From<SearchSetCardsError> for ApiError {
    fn from(value: SearchSetCardsError) -> Self {
        match value {
            SearchSetCardsError::UnknownSet => Self::NotFound(value.to_string()),
            SearchSetCardsError::OtherSet => Self::UnprocessableEntity(value.to_string()),
            SearchSetCardsError::Catalog(e) => e.into(),
            SearchSetCardsError::Search(e) => e.to_500(),
        }
    }
}

/// Searches the set with `code`'s cards with the [`CardQuery`] in the body, which holds its set filter to that set's name: public card data only, a page at most [`Limit::MAX`](zwipe_core::domain::card::search_card::card_filter::query::Limit::MAX) long.
///
/// # Errors
///
/// Returns 404 for a code the set catalog doesn't hold, 422 for a query whose set filter is anything but that set, and 500 when the catalog or the search fails.
pub async fn search_set_cards(
    State(state): State<AppState>,
    Path(code): Path<String>,
    Json(body): Json<CardQuery>,
) -> Result<(StatusCode, Json<Vec<Card>>), ApiError> {
    state
        .card_service
        .search_set_cards(&code, &body)
        .await
        .map_err(ApiError::from)
        .map(|cards| (StatusCode::OK, Json(cards)))
}
