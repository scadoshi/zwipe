//! The set catalog handler.

use axum::Json;
use axum::extract::State;
use reqwest::StatusCode;
use zwipe_core::domain::card::set_catalog::CatalogSet;

use crate::domain::card::ports::CardService;
use crate::inbound::http::{ApiError, AppState};

/// Returns the set catalog: every set a card search can show, sets still to be released first,
/// then newest first. Open to signed-out callers.
///
/// # Errors
///
/// Returns 500 on a database failure.
pub async fn get_set_catalog(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<Vec<CatalogSet>>), ApiError> {
    state
        .card_service
        .fetch_set_catalog()
        .await
        .map_err(ApiError::from)
        .map(|sets| (StatusCode::OK, Json(sets)))
}
