//! Health check handlers.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use chrono::Utc;
use serde::Serialize;
use serde_json::{Value, json};

use crate::domain::health::ports::HealthService;
use crate::inbound::http::AppState;

// == root ==

/// Root endpoint response with package name, version, and status.
#[derive(Debug, Serialize)]
#[expect(missing_docs, reason = "each field is named for the value it carries")]
pub struct RootResponse {
    pub message: String,
    pub version: String,
    pub status: String,
}

impl RootResponse {
    fn new(message: &str, version: &str, status: &str) -> Self {
        Self {
            message: message.to_string(),
            version: version.to_string(),
            status: status.to_string(),
        }
    }
}

/// Returns package name, version, and status.
pub async fn root() -> Json<Value> {
    Json(json!(RootResponse::new(
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION"),
        "ready",
    )))
}

// == health ==

#[derive(Debug, Serialize)]
struct HealthCheckResponse {
    status: String,
    version: String,
    timestamp: String,
}

impl HealthCheckResponse {
    fn new(status: &str) -> Self {
        Self {
            status: status.to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            timestamp: Utc::now().to_rfc3339(),
        }
    }
}

/// Returns healthy if the server is reachable.
pub async fn is_server_running() -> Json<Value> {
    Json(json!(HealthCheckResponse::new("healthy")))
}

/// Pings the database and reports connectivity status, with a 503 when it can't be reached.
pub async fn are_server_and_database_running(
    State(state): State<AppState>,
) -> (StatusCode, Json<Value>) {
    let (code, status) = match state.health_service.check_database().await {
        Ok(()) => (StatusCode::OK, "healthy"),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "cannot connect to database",
        ),
    };

    (code, Json(json!(HealthCheckResponse::new(status))))
}
