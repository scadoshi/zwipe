//! Health + root endpoints through the real router. `/health/database` pings
//! Postgres, so this also proves the test pool wiring end to end.
//!
//! Requires `DATABASE_URL`: `set -a; source zerver/.env; set +a`.

use zwipe_core::http::paths::{DATABASE_HEALTH_ROUTE, HEALTH_ROUTE, SERVER_HEALTH_ROUTE};
mod common;

use axum::http::StatusCode;
use common::TestApp;

#[sqlx::test]
async fn health_and_root_ok(pool: sqlx::PgPool) {
    let app = TestApp::new(pool);
    for path in [
        "/",
        HEALTH_ROUTE,
        SERVER_HEALTH_ROUTE,
        DATABASE_HEALTH_ROUTE,
    ] {
        let (status, _) = app.get(path, None).await;
        assert_eq!(status, StatusCode::OK, "GET {path}");
    }
}

#[sqlx::test]
async fn a_database_out_of_reach_answers_503(pool: sqlx::PgPool) {
    let app = TestApp::new(pool.clone());
    pool.close().await;
    for path in [HEALTH_ROUTE, DATABASE_HEALTH_ROUTE] {
        let (status, body) = app.get(path, None).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "GET {path}");
        assert_eq!(
            body["status"], "cannot connect to database",
            "GET {path} says what is wrong"
        );
    }
    let (status, _) = app.get(SERVER_HEALTH_ROUTE, None).await;
    assert_eq!(status, StatusCode::OK, "the server itself is up");
}
