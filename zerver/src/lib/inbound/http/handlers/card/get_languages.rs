//! Distinct language names handler.

use axum::Json;
use axum::extract::State;
use reqwest::StatusCode;

use crate::domain::card::ports::CardService;
use crate::inbound::http::{ApiError, AppState};

/// Returns distinct language names.
///
/// # Errors
///
/// Returns 500 on a database failure.
pub async fn get_languages(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<Vec<String>>), ApiError> {
    state
        .card_service
        .fetch_languages()
        .await
        .map_err(ApiError::from)
        .map(|languages| (StatusCode::OK, Json(languages)))
}
