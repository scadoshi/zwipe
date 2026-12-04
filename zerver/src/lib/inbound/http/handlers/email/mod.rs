//! Email preference handlers: the one-click unsubscribe from outreach email.

use axum::extract::{Query, State};
use axum::http::StatusCode;

use crate::domain::outreach::models::unsubscribe::UnsubscribeLink;
use crate::domain::outreach::services::UnsubscribeError;
use crate::inbound::http::{ApiError, AppState};

/// Stops the occasional emails Scotty sends, for the account the link's `u` and `t` name.
///
/// Mail clients post here for one-click unsubscribe (RFC 8058) with a body of
/// `List-Unsubscribe=One-Click`, and zite's unsubscribe page posts here after its button; the body
/// is never read, only the query. A GET is not routed, so a link scanner that opens the URL
/// unsubscribes no one. Idempotent.
///
/// # Errors
///
/// Returns 422 for a link that does not verify, and 500 when the server has no unsubscribe
/// secret or the database fails.
pub async fn unsubscribe(
    State(state): State<AppState>,
    Query(link): Query<UnsubscribeLink>,
) -> Result<StatusCode, ApiError> {
    match state.outreach_service.unsubscribe(&link).await {
        Ok(()) => Ok(StatusCode::NO_CONTENT),
        Err(UnsubscribeError::InvalidLink) => Err(ApiError::UnprocessableEntity(
            UnsubscribeError::InvalidLink.to_string(),
        )),
        Err(e @ UnsubscribeError::NotConfigured) => {
            Err(ApiError::InternalServerError(format!("unsubscribe: {e}")))
        }
        Err(UnsubscribeError::Database(e)) => {
            Err(ApiError::InternalServerError(format!("unsubscribe: {e:#}")))
        }
    }
}
