//! Tune handlers: its status, a deck's cuts and adds, and what the player did with each.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;
use zwipe_core::http::contracts::tune::{
    HttpTuneCut, HttpTuneCuts, HttpTuneEvent, HttpTuneRating, HttpTuneRun, HttpTuneStatus,
    TuneFailure, TuneRunState, TuneStage,
};

use crate::domain::tune::models::{
    CheckedCut, CutsOutcome, Failure, RatedCut, Rating, RunReport, RunState, Stage, TuneError,
    TuneStatus,
};
use crate::inbound::http::middleware::AuthenticatedUser;
use crate::inbound::http::{ApiError, AppState, To500};

impl From<TuneError> for ApiError {
    fn from(value: TuneError) -> Self {
        match value {
            TuneError::Deck(e) => ApiError::from(e),
            TuneError::Database(e) => ApiError::from(e),
            TuneError::Advisor(e) => e.to_500(),
            TuneError::UnknownCut => Self::NotFound("cut not found".to_string()),
            TuneError::UnknownRun => Self::NotFound("run not found".to_string()),
            TuneError::Closed => Self::NotFound("tune not found".to_string()),
            TuneError::Note(e) => Self::UnprocessableEntity(e.to_string()),
        }
    }
}

impl From<TuneStatus> for HttpTuneStatus {
    fn from(value: TuneStatus) -> Self {
        Self {
            enabled: value.enabled,
            runs_left: value.runs_left,
            paused: value.paused,
            down: value.down,
            runs_used: value.runs_used,
            wanted_more: value.wanted_more,
            needs_verified_email: value.needs_verified_email,
        }
    }
}

/// `cuts` as a client reads them, each marked when its card is among `rated`, with the verdict
/// it was rated with. A run's adds are read the same way.
fn cuts_with_ratings(cuts: Vec<CheckedCut>, rated: &[RatedCut]) -> Vec<HttpTuneCut> {
    let shown = cuts.into_iter().map(|cut| {
        let rating = rated
            .iter()
            .find(|rating| rating.scryfall_data_id == cut.scryfall_data_id);
        HttpTuneCut {
            rated: rating.is_some(),
            verdict: rating.and_then(|rating| rating.verdict),
            scryfall_data_id: cut.scryfall_data_id,
            reason: cut.reason,
            charts: cut.charts,
        }
    });
    shown.collect()
}

impl From<CutsOutcome> for HttpTuneCuts {
    fn from(value: CutsOutcome) -> Self {
        match value {
            CutsOutcome::Cuts {
                run_id,
                cuts,
                rated,
                runs_left,
            } => Self::Cuts {
                run_id,
                cuts: cuts_with_ratings(cuts, &rated),
                runs_left,
                fresh: false,
            },
            // No run stands behind this answer, and with no cut in it nothing is ever sent
            // back about one, so the run it names is the nil id.
            CutsOutcome::TooSmall { runs_left } => Self::Cuts {
                run_id: Uuid::nil(),
                cuts: Vec::new(),
                runs_left,
                fresh: false,
            },
            CutsOutcome::Running { run_id, runs_left } => Self::Running { run_id, runs_left },
            CutsOutcome::NoRunsLeft => Self::NoRunsLeft,
            CutsOutcome::Paused => Self::Paused,
            CutsOutcome::Down => Self::Down,
            CutsOutcome::Off => Self::Off,
        }
    }
}

impl From<RunReport> for HttpTuneRun {
    fn from(value: RunReport) -> Self {
        let RunReport {
            run,
            rated,
            runs_left,
        } = value;
        Self {
            state: match run.state {
                RunState::Running => TuneRunState::Running,
                RunState::Done => TuneRunState::Done,
                RunState::Failed => TuneRunState::Failed,
            },
            stage: match run.progress.stage {
                Stage::Reading => TuneStage::Reading,
                Stage::Picking => TuneStage::Picking,
                Stage::Checking => TuneStage::Checking,
            },
            candidates: run.progress.candidates,
            checked: run.progress.checked,
            to_check: run.progress.to_check,
            started_at: run.started_at,
            cuts: cuts_with_ratings(run.cuts, &rated),
            adds: cuts_with_ratings(run.adds, &rated),
            runs_left,
            failure: run.failure.map(|failure| match failure {
                Failure::ProviderDown => TuneFailure::ProviderDown,
            }),
        }
    }
}

/// Returns whether Tune can run for the authenticated user: on or off, runs left today, paused
/// or not. It is off for an account Tune isn't open to, as it is on a server with Tune off.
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

/// Starts finding the cards the authenticated user's deck would miss least and answers at once:
/// the saved cuts when the deck hasn't changed, no cuts for a deck too small to cut from, else
/// the id of the run now at work. Answers 200
/// with an outcome of its own when nothing ran: no runs left today, paused for the month, down
/// while the AI provider refuses calls, or Tune off, which is also the answer for an account Tune isn't open to.
///
/// # Errors
///
/// Returns 404 when the deck is missing or isn't the caller's, and 500 on a database failure.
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

/// Starts finding the cards the authenticated user's deck is missing and answers at once with
/// the id of the run to read: the finished run when the deck hasn't changed, else the run now
/// at work. Answers 200 with an outcome of its own when nothing ran: no runs left today, paused
/// for the month, down while the AI provider refuses calls, or Tune off, which is also the
/// answer for an account Tune isn't open to.
///
/// # Errors
///
/// Returns 404 when the deck is missing or isn't the caller's, and 500 on a database failure.
pub async fn create_tune_adds(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
) -> Result<(StatusCode, Json<HttpTuneCuts>), ApiError> {
    state
        .tune_service
        .adds(user.id, deck_id)
        .await
        .map_err(ApiError::from)
        .map(|outcome| (StatusCode::OK, Json(outcome.into())))
}

/// Returns one of the authenticated user's runs as it stands: its state, how far it has come and
/// the cuts that have passed so far.
///
/// # Errors
///
/// Returns 404 when the run doesn't exist or isn't the caller's, and 500 on a database failure.
pub async fn get_tune_run(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Path(run_id): Path<Uuid>,
) -> Result<(StatusCode, Json<HttpTuneRun>), ApiError> {
    state
        .tune_service
        .run(user.id, run_id)
        .await
        .map_err(ApiError::from)
        .map(|run| (StatusCode::OK, Json(run.into())))
}

/// Records what the authenticated user did with one cut of one of their runs.
///
/// # Errors
///
/// Returns 404 when the run isn't the caller's, hasn't shown a cut of that card, or Tune isn't
/// open to the caller, 422 for a malformed body, and 500 on a database failure.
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

/// Stores what the authenticated user thought of one cut of one of their runs, in place of any
/// rating they gave it before. A note has its control characters taken out and its ends trimmed
/// before it is counted.
///
/// # Errors
///
/// Returns 404 when the run isn't the caller's, hasn't shown a cut of that card, the reason is
/// one only the other list is offered, or Tune isn't open to the caller, 422 for a malformed
/// body or a note longer than the limit, and 500 on a database failure.
pub async fn create_tune_rating(
    user: AuthenticatedUser,
    State(state): State<AppState>,
    Path(run_id): Path<Uuid>,
    Json(body): Json<HttpTuneRating>,
) -> Result<StatusCode, ApiError> {
    let rating = Rating::try_from(body).map_err(TuneError::from)?;
    state
        .tune_service
        .rate(user.id, run_id, &rating)
        .await
        .map_err(ApiError::from)?;
    Ok(StatusCode::NO_CONTENT)
}

/// Records that the authenticated user asked for more runs today. Asking again the same day
/// answers the same and records nothing more.
///
/// # Errors
///
/// Returns 404 when Tune is off, isn't open to the caller, or the caller still has a run left
/// today, and 500 on a database failure.
pub async fn create_tune_want_more(
    user: AuthenticatedUser,
    State(state): State<AppState>,
) -> Result<StatusCode, ApiError> {
    state
        .tune_service
        .want_more(user.id)
        .await
        .map_err(ApiError::from)?;
    Ok(StatusCode::NO_CONTENT)
}
