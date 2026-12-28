//! Tune handlers: its status, a deck's cuts, and what the player did with each.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;
use zwipe_core::http::contracts::tune::{HttpTuneCut, HttpTuneCuts, HttpTuneEvent, HttpTuneStatus};

use crate::domain::tune::models::{CheckedCut, CutsOutcome, TuneError, TuneStatus};
use crate::inbound::http::middleware::AuthenticatedUser;
use crate::inbound::http::{ApiError, AppState, To500};

impl From<TuneError> for ApiError {
    fn from(value: TuneError) -> Self {
        match value {
            TuneError::Deck(e) => ApiError::from(e),
            TuneError::Database(e) => ApiError::from(e),
            TuneError::Advisor(e) => e.to_500(),
            TuneError::UnknownCut => Self::NotFound("cut not found".to_string()),
        }
    }
}

impl From<TuneStatus> for HttpTuneStatus {
    fn from(value: TuneStatus) -> Self {
        Self {
            enabled: value.enabled,
            runs_left: value.runs_left,
            paused: value.paused,
        }
    }
}

impl From<CheckedCut> for HttpTuneCut {
    fn from(value: CheckedCut) -> Self {
        Self {
            scryfall_data_id: value.scryfall_data_id,
            reason: value.reason,
            charts: value.charts,
        }
    }
}

impl From<CutsOutcome> for HttpTuneCuts {
    fn from(value: CutsOutcome) -> Self {
        match value {
            CutsOutcome::Cuts {
                run_id,
                cuts,
                runs_left,
                fresh,
            } => Self::Cuts {
                run_id,
                cuts: cuts.into_iter().map(HttpTuneCut::from).collect(),
                runs_left,
                fresh,
            },
            CutsOutcome::NoRunsLeft => Self::NoRunsLeft,
            CutsOutcome::Paused => Self::Paused,
            CutsOutcome::Off => Self::Off,
        }
    }
}

/// Returns whether Tune can run for the authenticated user: on or off, runs left today, paused
/// or not.
///
/// # Errors
///
/// Returns 500 on a database failure.
pub async fn get_tune_status(
    user: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<(StatusCode, Json<HttpTuneStatus>), ApiError> {
    state
        .tune_service
        .status(user.id)
        .await
        .map_err(ApiError::from)
        .map(|status| (StatusCode::OK, Json(status.into())))
}

/// Returns the cards the authenticated user's deck would miss least: a saved answer when the
/// deck hasn't changed, else a fresh run. Answers 200 with an outcome of its own when nothing
/// ran: no runs left today, paused for the month, or Tune off.
///
/// # Errors
///
/// Returns 404 when the deck is missing or isn't the caller's, and 500 when the run fails or on
/// a database failure.
pub async fn create_tune_cuts(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
) -> Result<(StatusCode, Json<HttpTuneCuts>), ApiError> {
    state
        .tune_service
        .cuts(user.id, deck_id)
        .await
        .map_err(ApiError::from)
        .map(|outcome| (StatusCode::OK, Json(outcome.into())))
}

/// Records what the authenticated user did with one cut of one of their runs.
///
/// # Errors
///
/// Returns 404 when the run isn't the caller's, isn't finished or doesn't cut that card, 422
/// for a malformed body, and 500 on a database failure.
pub async fn create_tune_event(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Path(run_id): Path<Uuid>,
    Json(body): Json<HttpTuneEvent>,
) -> Result<StatusCode, ApiError> {
    state
        .tune_service
        .record_event(user.id, run_id, body.scryfall_data_id, body.action)
        .await
        .map_err(ApiError::from)?;
    Ok(StatusCode::NO_CONTENT)
}
