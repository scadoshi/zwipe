//! Distinct card type names handler.

use axum::Json;
use axum::extract::State;
use reqwest::StatusCode;

use crate::domain::card::ports::CardService;
use crate::inbound::http::{ApiError, AppState};

/// Returns distinct card type names.
///
/// # Errors
///
/// Returns 500 on a database failure.
pub async fn get_card_types(
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<Vec<String>>), ApiError> {
    state
        .card_service
        .fetch_card_types()
        .await
        .map_err(ApiError::from)
        .map(|all_types| (StatusCode::OK, Json(all_types)))
}
