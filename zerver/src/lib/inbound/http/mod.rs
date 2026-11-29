//! HTTP layer: Axum server, error mapping, middleware, and route definitions.

pub mod cache;
pub mod family_limit;
pub mod handlers;
pub mod limiter_purge;
pub mod middleware;
pub mod rate_limits;
pub mod routes;
pub mod share_preview;
pub mod swipe_cap;

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow};
use axum::extract::Request;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use dashmap::DashMap;
use thiserror::Error;
use tokio::net;
use tokio_util::task::TaskTracker;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::timeout::TimeoutLayer;
use uuid::Uuid;
use zwipe_core::domain::collection::limits::MAX_BODY_BYTES;
use zwipe_core::http::paths::CHANGELOG_ROUTE;

use crate::domain::auth::access_token::JwtSecret;
use crate::domain::auth::ports::AuthService;
use crate::inbound::http::rate_limits::RateLimits;
use crate::wiring::{Auth, Cards, Collections, Decks, Health, Metrics, Users};

// == error ==

/// Shared error vocabulary between the server and its clients.
///
/// The server produces these from domain errors and renders them in `IntoResponse`,
/// the **single exit path**: `InternalServerError` logs its carried detail there
/// and sends a generic body, so an unlogged 500 is structurally impossible. Other
/// variants forward their message to the client verbatim (4xx messages are
/// user-safe copy by contract). Clients rebuild the vocabulary from
/// `(status, body)` in their own error layer (zwiper's `ClientError`); transport
/// failures never enter this type.
#[derive(Debug, Error, Clone)]
#[expect(
    missing_docs,
    reason = "each variant is named for the HTTP status it answers with"
)]
pub enum ApiError {
    #[error("{0}")]
    InternalServerError(String),
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    UnprocessableEntity(String),
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    TooManyRequests(String),
    /// The request clashes with the current state: a name, address or card
    /// that is already taken. An app older than the client version floor
    /// folds it into a generic error.
    #[error("{0}")]
    Conflict(String),
}

impl From<anyhow::Error> for ApiError {
    fn from(value: anyhow::Error) -> Self {
        Self::InternalServerError(format!("{value:#}"))
    }
}

impl From<uuid::Error> for ApiError {
    fn from(value: uuid::Error) -> Self {
        Self::UnprocessableEntity(format!("failed to parse uuid: {value}"))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        // Single exit path: every error response is logged here, tiered by fault.
        // 500s are our fault (error, full detail, generic body); 4xx are client
        // behavior (warn, message is user-safe so it logs and ships verbatim).
        let (status, message) = match self {
            ApiError::InternalServerError(detail) => {
                tracing::error!("{detail}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal server error".to_string(),
                )
            }
            ApiError::BadRequest(message) => (StatusCode::BAD_REQUEST, message),
            ApiError::UnprocessableEntity(message) => (StatusCode::UNPROCESSABLE_ENTITY, message),
            ApiError::Unauthorized(message) => (StatusCode::UNAUTHORIZED, message),
            ApiError::NotFound(message) => (StatusCode::NOT_FOUND, message),
            ApiError::Forbidden(message) => (StatusCode::FORBIDDEN, message),
            ApiError::TooManyRequests(message) => (StatusCode::TOO_MANY_REQUESTS, message),
            ApiError::Conflict(message) => (StatusCode::CONFLICT, message),
        };
        if status != StatusCode::INTERNAL_SERVER_ERROR {
            tracing::warn!("{} {}", status.as_u16(), message);
        }
        (status, message).into_response()
    }
}

/// Converts an error to [`ApiError::InternalServerError`], capturing the full
/// debug repr and a backtrace into the variant while the concrete type still
/// exists. No logging happens here; `IntoResponse` is the single exit path
/// that logs the carried detail before stripping it from the response.
trait To500 {
    /// Capture diagnostics and convert to [`ApiError::InternalServerError`].
    fn to_500(self) -> ApiError;
}

impl<E> To500 for E
where
    E: std::error::Error,
{
    fn to_500(self) -> ApiError {
        ApiError::InternalServerError(format!("{:?}\n{}", self, anyhow!("{self}").backtrace()))
    }
}

// == security headers ==

/// Adds security-relevant HTTP response headers to every response.
///
/// - `X-Content-Type-Options: nosniff` prevents MIME-type sniffing
/// - `X-Frame-Options: DENY` prevents clickjacking via iframe embedding
/// - `Referrer-Policy: strict-origin-when-cross-origin` limits referrer leakage
async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    response
}

/// Answers the changelog, which is public and the same for every requester, to any origin and
/// never with credentials. The edge cache may hand one stored copy to every origin, so a copy that
/// named one origin would fail the others' CORS check.
async fn public_changelog_cors(request: Request, next: Next) -> Response {
    let public = request.uri().path() == CHANGELOG_ROUTE;
    let mut response = next.run(request).await;
    if public {
        let headers = response.headers_mut();
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_ORIGIN,
            HeaderValue::from_static("*"),
        );
        headers.remove(header::ACCESS_CONTROL_ALLOW_CREDENTIALS);
    }
    response
}

// == server ==

/// Largest request body accepted on any route but the collection routes, in bytes (2 MiB).
const REQUEST_BODY_LIMIT: usize = 2 * 1024 * 1024;

/// How long a request may run before it is answered with 408.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Bind address and CORS origins for the HTTP server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpServerConfig<'a> {
    /// Address to bind the TCP listener to (e.g. `"0.0.0.0:3000"`).
    pub bind_address: &'a str,
    /// Origins permitted by CORS policy.
    pub allowed_origins: Vec<HeaderValue>,
    /// Minimum app version allowed (force-update gate); `"0.0.0"` = open.
    pub min_client_version: String,
    /// Public web base URL (e.g. `https://zwipe.net`); used for outbound
    /// User-Agent contact info.
    pub web_base_url: String,
}

/// Shared application state holding all service implementations.
///
/// Each service is its concrete type from [`crate::wiring`], so handlers take
/// `State<AppState>` with no generic parameters.
#[derive(Clone, Debug)]
#[expect(
    missing_docs,
    reason = "each service field is named for the service it holds"
)]
pub struct AppState {
    pub auth_service: Arc<Auth>,
    pub user_service: Arc<Users>,
    pub health_service: Arc<Health>,
    pub card_service: Arc<Cards>,
    pub deck_service: Arc<Decks>,
    pub metrics_service: Arc<Metrics>,
    pub collection_service: Arc<Collections>,
    /// Per-user debounce cache for `users.last_active_at` bumps.
    pub last_active_cache: Arc<DashMap<Uuid, Instant>>,
    /// The hour's featured flavor card, deadline-pinned to the top of the
    /// next UTC hour (see `handlers::card::featured_flavor`).
    pub featured_flavor: Arc<cache::TtlSlot<zwipe_core::domain::card::Card>>,
    /// Minimum app version allowed (force-update gate); `"0.0.0"` = open.
    pub min_client_version: Arc<str>,
    /// Public web base URL (e.g. `https://zwipe.net`); used for outbound
    /// User-Agent contact info.
    pub web_base_url: Arc<str>,
    /// Per-account swipe windows that cap usage batches.
    pub swipe_cap: Arc<swipe_cap::SwipeCap>,
    /// Draws shared decks' preview images and keeps recent ones.
    pub share_preview: Arc<share_preview::SharePreview>,
}

/// Every service the server holds.
#[derive(Debug)]
pub struct Services {
    /// Registration, login and sessions.
    pub auth: Auth,
    /// Profiles and settings.
    pub users: Users,
    /// Health checks.
    pub health: Health,
    /// Card search and lookups.
    pub cards: Cards,
    /// Decks and their cards.
    pub decks: Decks,
    /// Usage events and counters.
    pub metrics: Metrics,
    /// Collections.
    pub collections: Collections,
}

/// Axum HTTP server with pre-configured routes and middleware.
#[derive(Debug)]
pub struct HttpServer {
    router: axum::Router,
    listener: net::TcpListener,
    /// The auth service's emails sent off the request path, which a shutdown lets finish.
    background_sends: TaskTracker,
}

/// Assembles the full Axum router (routes + the middleware stack) from
/// application state. Split out of `HttpServer::new` so integration tests can
/// drive the router directly (`tower::ServiceExt::oneshot`) with no socket bind.
pub fn build_router(
    state: AppState,
    jwt_secret: JwtSecret,
    allowed_origins: Vec<HeaderValue>,
) -> axum::Router {
    build_router_with(state, jwt_secret, allowed_origins, &RateLimits::default())
}

/// [`build_router`] with its rate limiters' buckets set by `limits`.
pub fn build_router_with(
    state: AppState,
    jwt_secret: JwtSecret,
    allowed_origins: Vec<HeaderValue>,
    limits: &RateLimits,
) -> axum::Router {
    // RequestId is set by SetRequestIdLayer before TraceLayer fires, so it's
    // available as a request extension when we build the span.
    let trace_layer = tower_http::trace::TraceLayer::new_for_http().make_span_with(
        |request: &axum::extract::Request<_>| {
            let uri = request.uri().to_string();
            let request_id = request
                .extensions()
                .get::<tower_http::request_id::RequestId>()
                .and_then(|id| id.header_value().to_str().ok())
                .unwrap_or("");
            tracing::info_span!(
                "http_request",
                method = ?request.method(),
                uri,
                request_id = %request_id,
            )
        },
    );

    // Layer order is innermost-first, outermost-last. Request flows outer→inner;
    // response flows inner→outer. Effective stack: SetRequestId → PropagateRequestId
    // → trace → CatchPanic → Compression → Cors → security_headers → Timeout(30s)
    // → RequestBodyLimit (innermost: 2 MiB, or the collection routes' own cap).
    let x_request_id = header::HeaderName::from_static("x-request-id");
    let cookie_origins =
        handlers::auth::cookie_session::CookieOrigins(allowed_origins.clone().into());
    axum::Router::new()
        .merge(
            // last-active layer wraps private routes only: it peeks the Bearer
            // token, so it must sit where every request carries one
            routes::private_routes(jwt_secret.clone(), limits)
                .layer(RequestBodyLimitLayer::new(REQUEST_BODY_LIMIT))
                .layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    middleware::track_last_active,
                )),
        )
        .merge(
            routes::collection_routes(jwt_secret, limits)
                .layer(RequestBodyLimitLayer::new(MAX_BODY_BYTES))
                .layer(axum::middleware::from_fn_with_state(
                    state.clone(),
                    middleware::track_last_active,
                )),
        )
        .merge(routes::public_routes(limits).layer(RequestBodyLimitLayer::new(REQUEST_BODY_LIMIT)))
        .layer(axum::Extension(cookie_origins))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ))
        .layer(axum::middleware::from_fn(security_headers))
        .layer(
            CorsLayer::new()
                .allow_origin(allowed_origins)
                .allow_methods([
                    Method::GET,
                    Method::POST,
                    Method::PUT,
                    Method::PATCH,
                    Method::DELETE,
                ])
                .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION])
                // The browser hides these from a page unless they are exposed:
                // the edge cache's `Age` says how old a cached copy is, and a
                // rate limiter's `Retry-After` how long to wait.
                .expose_headers([header::AGE, header::RETRY_AFTER])
                // The browser's session routes carry the refresh cookie. Sound
                // only because the origins are an explicit list, never `*`.
                .allow_credentials(true),
        )
        // Outside the CORS layer, so it has the last word on the changelog's headers.
        .layer(axum::middleware::from_fn(public_changelog_cors))
        .layer(CompressionLayer::new())
        .layer(CatchPanicLayer::new())
        .layer(trace_layer)
        .layer(PropagateRequestIdLayer::new(x_request_id.clone()))
        .layer(SetRequestIdLayer::new(x_request_id, MakeRequestUuid))
        .with_state(state)
}

impl HttpServer {
    /// Builds routes, applies tracing and CORS middleware, and binds the TCP listener.
    ///
    /// # Errors
    ///
    /// Fails when the listener can't bind to the configured address.
    pub async fn new(services: Services, config: HttpServerConfig<'_>) -> anyhow::Result<Self> {
        let Services {
            auth,
            users,
            health,
            cards,
            decks,
            metrics,
            collections,
        } = services;
        let jwt_secret = auth.jwt_secret().clone();
        let background_sends = auth.background_sends().clone();
        let state = AppState {
            auth_service: Arc::new(auth),
            user_service: Arc::new(users),
            health_service: Arc::new(health),
            card_service: Arc::new(cards),
            deck_service: Arc::new(decks),
            metrics_service: Arc::new(metrics),
            collection_service: Arc::new(collections),
            last_active_cache: Arc::new(DashMap::new()),
            featured_flavor: Arc::new(cache::TtlSlot::new()),
            min_client_version: Arc::from(config.min_client_version.as_str()),
            web_base_url: Arc::from(config.web_base_url.as_str()),
            swipe_cap: Arc::new(swipe_cap::SwipeCap::new()),
            share_preview: Arc::new(share_preview::SharePreview::new(
                crate::outbound::scryfall_art::ArtSource::scryfall(&config.web_base_url),
            )),
        };

        let router = build_router(state, jwt_secret, config.allowed_origins);

        let listener = net::TcpListener::bind(&config.bind_address)
            .await
            .with_context(|| format!("failed to listen on {}", config.bind_address))?;

        Ok(Self {
            router,
            listener,
            background_sends,
        })
    }

    /// Starts serving HTTP requests. On a shutdown signal it stops taking requests, lets the
    /// ones in flight finish, then gives the emails still sending up to five seconds before it
    /// returns.
    ///
    /// # Errors
    ///
    /// Fails when the listener has no local address or the server stops with an
    /// error.
    pub async fn run(self) -> anyhow::Result<()> {
        tracing::info!("listening on {}", self.listener.local_addr()?);
        axum::serve(
            self.listener,
            self.router
                .into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("received error from running server")?;
        drain_background_sends(&self.background_sends, SEND_DRAIN).await;
        Ok(())
    }
}

/// Resolves when the process receives either SIGINT (Ctrl-C, dev) or SIGTERM
/// (systemd `stop`, container orchestrators). `axum::serve` uses this to stop
/// accepting connections and drain in-flight requests before exiting.
/// How long a shutdown waits for emails still sending once the last request is answered: long
/// enough for a send to Resend, short of the time a deploy gives the old process to stop.
const SEND_DRAIN: Duration = Duration::from_secs(5);

/// Lets the sends `sends` tracks finish, for at most `limit`, and answers how many were still
/// going when it stopped waiting. No new send starts after the server stops, so closing the
/// tracker only marks that the wait can end once the last one does. Returns at once with none.
async fn drain_background_sends(sends: &TaskTracker, limit: Duration) -> usize {
    sends.close();
    if tokio::time::timeout(limit, sends.wait()).await.is_err() {
        let left = sends.len();
        tracing::warn!(left, "shutdown: emails still sending were stopped");
        return left;
    }
    0
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{self, SignalKind};
        if let Ok(mut stream) = unix::signal(SignalKind::terminate()) {
            stream.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => tracing::info!("shutdown signal received (SIGINT)"),
        () = terminate => tracing::info!("shutdown signal received (SIGTERM)"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use http_body_util::BodyExt;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_send_in_flight_at_shutdown_finishes_before_the_server_exits() {
        let sends = TaskTracker::new();
        let sent = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&sent);
        sends.spawn(async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            flag.store(true, Ordering::SeqCst);
        });
        let started = tokio::time::Instant::now();

        let left = drain_background_sends(&sends, SEND_DRAIN).await;

        assert!(sent.load(Ordering::SeqCst), "the send finished");
        assert_eq!(left, 0);
        assert_eq!(
            started.elapsed(),
            Duration::from_secs(1),
            "no longer than the send"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn an_idle_shutdown_does_not_wait() {
        let started = tokio::time::Instant::now();

        let left = drain_background_sends(&TaskTracker::new(), SEND_DRAIN).await;

        assert_eq!(left, 0);
        assert_eq!(started.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn a_send_past_the_limit_is_left_behind_at_the_limit() {
        let sends = TaskTracker::new();
        sends.spawn(tokio::time::sleep(Duration::from_secs(60)));
        let started = tokio::time::Instant::now();

        let left = drain_background_sends(&sends, SEND_DRAIN).await;

        assert_eq!(left, 1, "the stuck send is reported");
        assert_eq!(started.elapsed(), SEND_DRAIN);
    }

    async fn body_of(error: ApiError) -> (StatusCode, String) {
        let response = error.into_response();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    /// `InternalServerError` carries its diagnostic detail (debug repr,
    /// backtrace) inside the variant so the exit can log it. The exit MUST
    /// strip it: forwarding the message like the 4xx arms do would leak
    /// internals to clients.
    #[tokio::test]
    async fn internal_server_error_body_never_leaks_carried_detail() {
        let detail = "connection refused (os error 111)\nstack backtrace: ...";
        let (status, body) = body_of(ApiError::InternalServerError(detail.to_string())).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, "internal server error");
    }

    #[tokio::test]
    async fn to_500_captures_detail_into_the_variant() {
        let error = std::io::Error::other("db exploded");
        match error.to_500() {
            ApiError::InternalServerError(detail) => assert!(detail.contains("db exploded")),
            other @ (ApiError::BadRequest(_)
            | ApiError::UnprocessableEntity(_)
            | ApiError::Unauthorized(_)
            | ApiError::NotFound(_)
            | ApiError::Forbidden(_)
            | ApiError::TooManyRequests(_)
            | ApiError::Conflict(_)) => panic!("expected InternalServerError, got {other:?}"),
        }
    }

    /// 4xx messages are user-safe copy by contract and ship verbatim.
    #[tokio::test]
    async fn four_xx_messages_pass_through_verbatim() {
        let cases = [
            (
                ApiError::UnprocessableEntity("deck name cannot be empty".into()),
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            (
                ApiError::Unauthorized("session expired".into()),
                StatusCode::UNAUTHORIZED,
            ),
            (
                ApiError::NotFound("deck not found".into()),
                StatusCode::NOT_FOUND,
            ),
            (
                ApiError::Forbidden("not your deck".into()),
                StatusCode::FORBIDDEN,
            ),
            (
                ApiError::TooManyRequests("slow down".into()),
                StatusCode::TOO_MANY_REQUESTS,
            ),
            (
                ApiError::Conflict("address already in use".into()),
                StatusCode::CONFLICT,
            ),
        ];
        for (error, expected_status) in cases {
            let message = error.to_string();
            let (status, body) = body_of(error).await;
            assert_eq!(status, expected_status);
            assert_eq!(body, message);
        }
    }
}
