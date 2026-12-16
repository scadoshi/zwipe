//! Public client-metadata handlers (app version gating).

use axum::Json;
use axum::http::StatusCode;
use zwipe_core::http::contracts::client::HttpMinClientVersion;
use zwipe_core::version::MIN_CLIENT_VERSION;

/// Returns the minimum app version this server supports,
/// [`MIN_CLIENT_VERSION`].
///
/// Public and unauthenticated: stale clients must be able to learn they're
/// gated without a valid session.
pub async fn get_min_client_version() -> (StatusCode, Json<HttpMinClientVersion>) {
    (
        StatusCode::OK,
        Json(HttpMinClientVersion {
            min_version: MIN_CLIENT_VERSION.to_string(),
        }),
    )
}
