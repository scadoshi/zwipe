//! Distinct keyword ability names handler.

use axum::Json;
use axum::extract::State;
use reqwest::StatusCode;

use crate::domain::card::ports::CardService;
use crate::inbound::http::{ApiError, AppState};

/// Returns distinct keyword ability names.
///
/// # Errors
///
/// Returns 500 on a database failure.
pub async fn get_keywords(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<Vec<String>>), ApiError> {
    state
        .card_service
        .fetch_keywords()
        .await
        .map_err(ApiError::from)
        .map(|all_keywords| (StatusCode::OK, Json(all_keywords)))
}
