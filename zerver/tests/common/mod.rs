//! Integration-test harness.
//!
//! Each test gets a fresh, migrated, isolated database via `#[sqlx::test]`
//! (requires `DATABASE_URL` in the env: `set -a; source zerver/.env`). We build
//! the real Axum router with [`build_router_with`] over that pool + a capturing fake
//! email sender, and drive it in-process with `tower::ServiceExt::oneshot`: no
//! socket, full middleware stack.

#![allow(
    dead_code,
    reason = "each test binary uses a different slice of the harness, so the unused set differs per binary"
)]
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::string_slice,
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "a test harness: helpers outside #[test] fns unwrap, index and slice the captured email body, and fold a counter into a fake port; a panic is the failure report"
)]

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Method, Request, StatusCode, header};
use chrono::NaiveDate;
use dashmap::DashMap;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::types::Json;
use sqlx::{PgPool, QueryBuilder};
use tokio_util::task::TaskTracker;
use tower::ServiceExt; // oneshot
use uuid::Uuid;
use zwipe::domain::auth::models::access_token::JwtSecret;
use zwipe::domain::email::models::{SendEmail, SendEmailError};
use zwipe::domain::email::ports::{EmailSender, SendEmailFuture};
use zwipe::domain::outreach::models::unsubscribe::UnsubscribeSecret;
use zwipe::domain::tune::models::{Audience, Limits, Settings};
use zwipe::domain::tune::ports::{Checking, DeckAdvisor};
use zwipe::domain::{auth, card, deck, health, metrics, user};
use zwipe::inbound::http::rate_limits::RateLimits;
use zwipe::inbound::http::{AppState, build_router_with};

/// The one origin the test router allows, for the browser's cookie routes.
pub(crate) const TEST_ORIGIN: &str = "https://app.zwipe.net";
use zwipe::outbound::sqlx::postgres::Postgres;
use zwipe_core::domain::card::scryfall_data::rarity::Rarity;
use zwipe_core::domain::card::slug::{card_slug, front_slug};

pub(crate) const TEST_JWT_SECRET: &str = "test-jwt-secret-that-is-at-least-32-characters-long";
/// The unsubscribe secret the test app checks links with.
pub(crate) const TEST_UNSUBSCRIBE_SECRET: &str = "test-unsubscribe-secret-at-least-32-characters";

/// Captures every outbound email instead of hitting Resend. Later slices read
/// the verify/reset token out of the last captured body.
#[derive(Clone, Debug, Default)]
pub(crate) struct FakeEmailSender {
    pub(crate) sent: Arc<Mutex<Vec<SendEmail>>>,
}

impl EmailSender for FakeEmailSender {
    fn send_email(&self, email: SendEmail) -> SendEmailFuture<'_> {
        // The push stays inside the future so it runs when the service awaits it, as the real send does.
        Box::pin(async move {
            self.sent.lock().unwrap().push(email);
            Ok::<(), SendEmailError>(())
        })
    }
}

impl FakeEmailSender {
    /// HTML body of the most recently sent email.
    pub(crate) fn last_body(&self) -> Option<String> {
        self.sent
            .lock()
            .unwrap()
            .last()
            .map(|e| e.html_body.clone())
    }

    /// Number of emails captured so far.
    pub(crate) fn count(&self) -> usize {
        self.sent.lock().unwrap().len()
    }

    /// Recipient of the most recently sent email.
    pub(crate) fn last_to(&self) -> Option<String> {
        self.sent.lock().unwrap().last().map(|e| e.to.clone())
    }

    /// Extracts the raw token from a `/{segment}/{token}` link in the most
    /// recent email body. The verify/reset flows embed the raw token there
    /// (`{web_base_url}/verify/{raw}`, `.../reset/{raw}`), exactly as a user
    /// would receive it. Returns `None` if no such link is present.
    pub(crate) fn last_token(&self, segment: &str) -> Option<String> {
        let body = self.last_body()?;
        let marker = format!("/{segment}/");
        let start = body.find(&marker)? + marker.len();
        let rest = &body[start..];
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '/'))
            .unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

// Distinct fake peer IP per TestApp so the per-IP governor limiter never shares
// state across tests running in parallel.
static IP_COUNTER: AtomicU32 = AtomicU32::new(1);

/// How long a provider refusal holds Tune down in tests: long enough to read the status while
/// it is down, short enough to wait out.
pub(crate) const WORKSHOP_TEST_DOWN_FOR: std::time::Duration =
    std::time::Duration::from_millis(1200);

/// Where Tune mails the operator in tests.
pub(crate) const WORKSHOP_TEST_OPERATOR: &str = "operator@test.local";

/// The model Tune's runs are stored and priced under in tests.
pub(crate) const WORKSHOP_TEST_MODEL: &str = "claude-haiku-5-5";

pub(crate) struct TestApp {
    pub(crate) router: axum::Router,
    pub(crate) pool: PgPool,
    pub(crate) emails: FakeEmailSender,
    /// The auth service's emails sent off the request path.
    background_sends: TaskTracker,
    fake_ip: SocketAddr,
}

impl TestApp {
    /// The app with the server's bursts on periods long enough that no bucket refills while a
    /// test runs, so a test that spends a burst sees the same answer however slow the run.
    pub(crate) fn new(pool: PgPool) -> Self {
        Self::with_limits(
            pool,
            &RateLimits::default().with_every_period(std::time::Duration::from_secs(3600)),
        )
    }

    /// The app with its rate limiters' buckets set by `limits`.
    pub(crate) fn with_limits(pool: PgPool, limits: &RateLimits) -> Self {
        Self::with_tune(pool, limits, None, Limits::new(3, 50), Audience::Granted)
    }

    /// The app with Tune asking `advisor` under `tune_limits`, open to `audience`, with one
    /// model proposing and checking each cut. With no advisor Tune is off, as on a server with
    /// no API key.
    pub(crate) fn with_tune(
        pool: PgPool,
        limits: &RateLimits,
        advisor: Option<Arc<dyn DeckAdvisor>>,
        tune_limits: Limits,
        audience: Audience,
    ) -> Self {
        let checking = Checking {
            each_cut: true,
            model: WORKSHOP_TEST_MODEL.to_string(),
        };
        let models = (WORKSHOP_TEST_MODEL, checking);
        Self::with_tune_models(pool, limits, advisor, tune_limits, audience, models)
    }

    /// [`Self::with_tune`] with `tune_models` naming the model that proposes, and whether each
    /// cut is checked and by which model.
    pub(crate) fn with_tune_models(
        pool: PgPool,
        limits: &RateLimits,
        advisor: Option<Arc<dyn DeckAdvisor>>,
        tune_limits: Limits,
        audience: Audience,
        tune_models: (&str, Checking),
    ) -> Self {
        let (tune_model, tune_checking) = tune_models;
        let db = Postgres::from_pool(pool.clone());
        let emails = FakeEmailSender::default();
        let jwt_secret = JwtSecret::new(TEST_JWT_SECRET).unwrap();

        // Mirrors zerver.rs service construction, with the fake email sender and
        // fixed test config.
        let auth_service = auth::services::Service::new(
            db.clone(),
            db.clone(),
            Arc::new(emails.clone()),
            jwt_secret.clone(),
            chrono::Duration::hours(24),
            "http://localhost".to_string(),
            "support@test.local".to_string(),
        );
        let background_sends = auth_service.background_sends().clone();
        let user_service = user::services::Service::new(db.clone());
        let health_service = health::services::Service::new(db.clone());
        let card_service = card::services::Service::new(db.clone());
        let deck_service = deck::services::Service::new(db.clone(), db.clone());
        let metrics_service = metrics::services::Service::new(db.clone());
        let tune_service = zwipe::domain::tune::services::Service::new(
            db.clone(),
            deck_service.clone(),
            db.clone(),
            zwipe::domain::access::services::Service::new(db.clone()),
            advisor,
            Settings {
                model: tune_model.to_string(),
                checking: tune_checking,
                limits: tune_limits,
                efforts: zwipe::domain::tune::ports::Efforts::default(),
                audience,
                down_for: WORKSHOP_TEST_DOWN_FOR,
            },
            Some(zwipe::domain::tune::ports::Operator {
                sender: Arc::new(emails.clone()),
                address: WORKSHOP_TEST_OPERATOR.to_owned(),
            }),
        );
        let outreach_service = zwipe::domain::outreach::services::Service::new(
            db,
            Some(UnsubscribeSecret::new(TEST_UNSUBSCRIBE_SECRET).unwrap()),
        );

        let state = AppState {
            auth_service: Arc::new(auth_service),
            user_service: Arc::new(user_service),
            health_service: Arc::new(health_service),
            card_service: Arc::new(card_service),
            deck_service: Arc::new(deck_service),
            metrics_service: Arc::new(metrics_service),
            outreach_service: Arc::new(outreach_service),
            tune_service: Arc::new(tune_service),
            last_active_cache: Arc::new(DashMap::new()),
            featured_flavor: Arc::new(zwipe::inbound::http::cache::TtlSlot::new()),
            web_base_url: Arc::from("http://localhost"),
            swipe_cap: Arc::new(zwipe::inbound::http::swipe_cap::SwipeCap::new()),
            share_preview: Arc::new(zwipe::inbound::http::share_preview::SharePreview::new(
                zwipe::outbound::scryfall_art::ArtSource::fixed(None),
            )),
        };

        let router = build_router_with(
            state,
            jwt_secret,
            vec![axum::http::HeaderValue::from_static(TEST_ORIGIN)],
            limits,
        );

        let n = IP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let o = n.to_be_bytes();
        let fake_ip = SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(10, o[1], o[2], o[3].max(1))),
            40000 + (n as u16 & 0x0fff),
        );

        Self {
            router,
            pool,
            emails,
            background_sends,
            fake_ip,
        }
    }

    /// Waits until every email the requests so far sent off the request path has finished, so
    /// the captured count is final.
    pub(crate) async fn settle_emails(&self) {
        self.background_sends.close();
        self.background_sends.wait().await;
        self.background_sends.reopen();
    }

    /// Waits for the background sends to finish, then checks at least `count` emails went out.
    pub(crate) async fn wait_for_emails(&self, count: usize) {
        self.settle_emails().await;
        assert!(
            self.emails.count() >= count,
            "expected {count} emails, got {}",
            self.emails.count()
        );
    }

    pub(crate) async fn send(
        &self,
        method: Method,
        path: &str,
        json: Option<Value>,
        token: Option<&str>,
    ) -> (StatusCode, Value) {
        self.send_from(self.fake_ip, method, path, json, token)
            .await
    }

    /// `send` from a chosen peer address, for tests about per-address limits.
    pub(crate) async fn send_from(
        &self,
        peer: SocketAddr,
        method: Method,
        path: &str,
        json: Option<Value>,
        token: Option<&str>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(t) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let body = match &json {
            Some(v) => {
                builder = builder.header(header::CONTENT_TYPE, "application/json");
                Body::from(serde_json::to_vec(v).unwrap())
            }
            None => Body::empty(),
        };
        let mut request = builder.body(body).unwrap();
        // The public routes' governor key-extractor reads the peer IP from
        // ConnectInfo; oneshot requests have none, so insert a fake one.
        request.extensions_mut().insert(ConnectInfo(peer));

        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        (status, value)
    }

    /// Sends a request with extra headers and returns the response headers
    /// too, for the cookie routes.
    pub(crate) async fn send_raw(
        &self,
        method: Method,
        path: &str,
        json: Option<Value>,
        token: Option<&str>,
        headers: &[(header::HeaderName, String)],
    ) -> (StatusCode, header::HeaderMap, Value) {
        let mut builder = Request::builder().method(method).uri(path);
        if let Some(t) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        for (name, value) in headers {
            builder = builder.header(name, value);
        }
        let body = match &json {
            Some(v) => {
                builder = builder.header(header::CONTENT_TYPE, "application/json");
                Body::from(serde_json::to_vec(v).unwrap())
            }
            None => Body::empty(),
        };
        let mut request = builder.body(body).unwrap();
        request.extensions_mut().insert(ConnectInfo(self.fake_ip));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let response_headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        (status, response_headers, value)
    }

    /// A bodyless request, answered with the response's status, headers and
    /// raw body, for routes that don't answer JSON.
    /// A JSON request, answered with the status and the body as JSON, or as a JSON string
    /// when the body is plain text, as an error's message is.
    pub(crate) async fn send_text(
        &self,
        method: Method,
        path: &str,
        json: Value,
        token: &str,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&json).unwrap()));
        let mut request = request.unwrap();
        request.extensions_mut().insert(ConnectInfo(self.fake_ip));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
        (status, body)
    }

    pub(crate) async fn send_bytes(
        &self,
        method: Method,
        path: &str,
    ) -> (StatusCode, header::HeaderMap, axum::body::Bytes) {
        self.send_bytes_from(self.fake_ip, method, path).await
    }

    /// `send_bytes` from a chosen peer address, for tests about per-address limits.
    pub(crate) async fn send_bytes_from(
        &self,
        peer: SocketAddr,
        method: Method,
        path: &str,
    ) -> (StatusCode, header::HeaderMap, axum::body::Bytes) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .unwrap();
        request.extensions_mut().insert(ConnectInfo(peer));
        let response = self.router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, headers, bytes)
    }

    pub(crate) async fn post(
        &self,
        path: &str,
        json: Value,
        token: Option<&str>,
    ) -> (StatusCode, Value) {
        self.send(Method::POST, path, Some(json), token).await
    }

    pub(crate) async fn get(&self, path: &str, token: Option<&str>) -> (StatusCode, Value) {
        self.send(Method::GET, path, None, token).await
    }

    pub(crate) async fn put(
        &self,
        path: &str,
        json: Value,
        token: Option<&str>,
    ) -> (StatusCode, Value) {
        self.send(Method::PUT, path, Some(json), token).await
    }

    pub(crate) async fn patch(
        &self,
        path: &str,
        json: Value,
        token: Option<&str>,
    ) -> (StatusCode, Value) {
        self.send(Method::PATCH, path, Some(json), token).await
    }

    pub(crate) async fn delete(&self, path: &str, token: Option<&str>) -> (StatusCode, Value) {
        self.send(Method::DELETE, path, None, token).await
    }

    /// DELETE carrying a JSON body (e.g. `delete-user`, which re-auths on a
    /// password in the request body).
    pub(crate) async fn delete_json(
        &self,
        path: &str,
        json: Value,
        token: Option<&str>,
    ) -> (StatusCode, Value) {
        self.send(Method::DELETE, path, Some(json), token).await
    }

    /// Mark a user's email verified via a direct write. Unverified accounts hit
    /// the deck/card caps; tests that need the higher limits call this.
    pub(crate) async fn verify_email(&self, user_id: &str) {
        let uid: uuid::Uuid = user_id.parse().unwrap();
        sqlx::query("UPDATE users SET email_verified_at = now() WHERE id = $1")
            .bind(uid)
            .execute(&self.pool)
            .await
            .unwrap();
    }

    /// [`Self::register`], then marks the email verified, which lifts an unverified account's
    /// caps; returns `(access_token, user_id)`.
    pub(crate) async fn register_verified(&self, username: &str) -> (String, String) {
        let (token, uid) = self.register(username).await;
        self.verify_email(&uid).await;
        (token, uid)
    }

    /// Creates a deck named `name` in `format` for the user holding `token`; returns its id.
    pub(crate) async fn create_deck(&self, token: &str, name: &str, format: &str) -> Uuid {
        let (status, deck) = self
            .post(
                zwipe_core::http::paths::DECK_ROUTE,
                json!({ "name": name, "format": format }),
                Some(token),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "create {name}: {deck}");
        deck["id"].as_str().unwrap().parse().unwrap()
    }

    /// Register a fresh user, wait for the verification email, then log in;
    /// returns `(access_token, user_id)`. Register answers without a session,
    /// so this is what the app does too. The login comes from its own address
    /// so it doesn't spend the test's login budget.
    pub(crate) async fn register(&self, username: &str) -> (String, String) {
        let session = self.register_on(username, None).await;
        (
            session["access_token"]["value"]
                .as_str()
                .unwrap()
                .to_string(),
            session["user"]["id"].as_str().unwrap().to_string(),
        )
    }

    /// [`Self::register`], with the login reporting `platform` (`None` sends
    /// no platform). Returns the whole login response.
    pub(crate) async fn register_on(&self, username: &str, platform: Option<&str>) -> Value {
        let emails_before = self.emails.count();
        let body = serde_json::json!({
            "username": username,
            "email": format!("{username}@test.local"),
            "password": "TestPass123!",
        });
        let (status, v) = self.post("/api/auth/register", body, None).await;
        assert_eq!(status, StatusCode::ACCEPTED, "register failed: {v}");
        self.wait_for_emails(emails_before + 1).await;

        let n = IP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let o = n.to_be_bytes();
        let login_ip = SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(11, o[1], o[2], o[3].max(1))),
            40000,
        );
        let mut login = serde_json::json!({ "identifier": username, "password": "TestPass123!" });
        if let Some(platform) = platform {
            login["platform"] = Value::from(platform);
        }
        let (status, v) = self
            .send_from(login_ip, Method::POST, "/api/auth/login", Some(login), None)
            .await;
        assert_eq!(status, StatusCode::OK, "login after register failed: {v}");
        v
    }
}

// == Card fixtures ==
//
// `cards` (the `scryfall_data` table) is a ~90-column wire mirror of the
// Scryfall API with ~35 NOT NULL columns and no domain `Default`. Building a
// full `ScryfallData` per test would drown the intent, so `card(name)` is a
// small builder over only the fields search / serve / ordering assert on;
// everything else gets a realistic constant. `seed_cards` writes the row plus
// its required `card_profiles` mate (the `latest_cards` view JOINs it) and
// refreshes both materialized views the migrations create empty.
//
// The raw INSERT is an unchecked `sqlx` query on purpose: test-only columns
// stay out of the committed `.sqlx` offline data. The defaults are chosen so
// every row round-trips back through `DatabaseScryfallData::try_from`: colors
// are WUBRG short names, rarity is a valid variant, and the JSONB columns
// deserialize into `Legalities` / `Prices` (both all-`Option`, so `{}` works).

// Distinct, stable ids in allocation order, with no `Uuid::new_v4()` (feature) and
// no `Math.random`-style nondeterminism, so ordering assertions are repeatable.
static CARD_SEQ: AtomicU64 = AtomicU64::new(1);

const ID_NS: u128 = 0x1000_0000_0000_0000_0000_0000_0000_0000;
const ORACLE_NS: u128 = 0x2000_0000_0000_0000_0000_0000_0000_0000;

/// A card row to seed. Build with [`card`] and the chainable setters; only the
/// fields tests care about are exposed, the rest are sane constants.
#[derive(Clone)]
pub(crate) struct CardFixture {
    id: Uuid,
    oracle_id: Option<Uuid>,
    name: String,
    layout: String,
    all_parts: Option<serde_json::Value>,
    cmc: Option<f64>,
    colors: Vec<String>,
    color_identity: Vec<String>,
    keywords: Option<Vec<String>>,
    mana_cost: Option<String>,
    oracle_text: Option<String>,
    power: Option<String>,
    toughness: Option<String>,
    produced_mana: Option<Vec<String>>,
    type_line: Option<String>,
    rarity: String,
    edhrec_rank: Option<i32>,
    usd: Option<String>,
    usd_foil: Option<String>,
    usd_etched: Option<String>,
    eur: Option<String>,
    set: String,
    set_name: String,
    set_id: Uuid,
    set_type: String,
    finishes: Vec<String>,
    collector_number: String,
    legalities: Value,
    flavor_text: Option<String>,
    artist: Option<String>,
    lang: String,
    digital: bool,
    oversized: bool,
    promo: bool,
    content_warning: Option<bool>,
    security_stamp: Option<String>,
    card_roles: Vec<String>,
    oracle_tags: Vec<String>,
}

/// Start a card fixture. Distinct `id` and `oracle_id` are assigned up front so
/// tests can reference them (`.id()`, `.oracle_id()`) for `/api/card/{id}`
/// lookups and ordering checks before seeding.
pub(crate) fn card(name: &str) -> CardFixture {
    let n = u128::from(CARD_SEQ.fetch_add(1, Ordering::Relaxed));
    CardFixture {
        id: Uuid::from_u128(ID_NS | n),
        oracle_id: Some(Uuid::from_u128(ORACLE_NS | n)),
        name: name.to_string(),
        layout: "normal".to_string(),
        all_parts: None,
        cmc: Some(0.0),
        colors: Vec::new(),
        color_identity: Vec::new(),
        keywords: None,
        mana_cost: None,
        oracle_text: None,
        power: None,
        toughness: None,
        produced_mana: None,
        type_line: Some("Creature".to_string()),
        rarity: "common".to_string(),
        edhrec_rank: None,
        usd: None,
        usd_foil: None,
        usd_etched: None,
        eur: None,
        set: "TST".to_string(),
        set_name: "Test Set".to_string(),
        set_id: Uuid::from_u128(0x5e7),
        set_type: "expansion".to_string(),
        finishes: vec!["nonfoil".to_string()],
        collector_number: n.to_string(),
        legalities: json!({}),
        flavor_text: None,
        artist: None,
        lang: "en".to_string(),
        digital: false,
        oversized: false,
        promo: false,
        content_warning: None,
        security_stamp: None,
        card_roles: Vec::new(),
        oracle_tags: Vec::new(),
    }
}

/// Splits a compact color string like `"WU"` into Scryfall short names
/// (`["W", "U"]`), ignoring anything that isn't a WUBRG letter. Pass `""` for
/// colorless.
fn colors_of(s: &str) -> Vec<String> {
    s.chars()
        .filter_map(|c| match c.to_ascii_uppercase() {
            l @ ('W' | 'U' | 'B' | 'R' | 'G') => Some(l.to_string()),
            _ => None,
        })
        .collect()
}

impl CardFixture {
    pub(crate) fn id(&self) -> Uuid {
        self.id
    }
    pub(crate) fn oracle_id(&self) -> Option<Uuid> {
        self.oracle_id
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// Set both `id` and `oracle_id`; use it when a test needs two printings of
    /// the same card (same `oracle_id`, different `id`).
    pub(crate) fn with_ids(mut self, id: Uuid, oracle_id: Option<Uuid>) -> Self {
        self.id = id;
        self.oracle_id = oracle_id;
        self
    }
    pub(crate) fn oracle(mut self, oracle_id: Option<Uuid>) -> Self {
        self.oracle_id = oracle_id;
        self
    }
    pub(crate) fn layout(mut self, layout: &str) -> Self {
        self.layout = layout.to_string();
        self
    }
    /// Marks this card as one half of a meld, or as the melded result.
    ///
    /// `role` is the card's own `component` entry: `"meld_result"` for the
    /// melded permanent, `"meld_part"` for a component. Both sides carry
    /// `layout = "meld"`, so this entry is the only thing separating them.
    pub(crate) fn meld(mut self, role: &str) -> Self {
        self.layout = "meld".to_string();
        self.all_parts = Some(json!([{
            "id": Uuid::nil(),
            "object": "related_card",
            "component": role,
            "name": self.name,
            "type_line": self.type_line,
            "uri": "https://api.scryfall.com/cards/0",
        }]));
        self
    }
    pub(crate) fn cmc(mut self, cmc: f64) -> Self {
        self.cmc = Some(cmc);
        self
    }
    /// Card colors, compact form (`"R"`, `"WU"`, `""` for colorless).
    pub(crate) fn colors(mut self, colors: &str) -> Self {
        self.colors = colors_of(colors);
        self
    }
    /// Color identity, compact form. Defaults to whatever `colors` was set to
    /// is NOT assumed; set both explicitly when they differ.
    pub(crate) fn color_identity(mut self, ci: &str) -> Self {
        self.color_identity = colors_of(ci);
        self
    }
    /// Shorthand: set `colors` and `color_identity` to the same value.
    pub(crate) fn mono(self, colors: &str) -> Self {
        let v = colors_of(colors);
        let mut s = self.colors(colors);
        s.color_identity = v;
        s
    }
    pub(crate) fn keywords(mut self, keywords: &[&str]) -> Self {
        self.keywords = Some(keywords.iter().map(ToString::to_string).collect());
        self
    }
    pub(crate) fn mana_cost(mut self, mana_cost: &str) -> Self {
        self.mana_cost = Some(mana_cost.to_string());
        self
    }
    pub(crate) fn oracle_text(mut self, text: &str) -> Self {
        self.oracle_text = Some(text.to_string());
        self
    }
    pub(crate) fn power(mut self, power: &str) -> Self {
        self.power = Some(power.to_string());
        self
    }
    pub(crate) fn toughness(mut self, toughness: &str) -> Self {
        self.toughness = Some(toughness.to_string());
        self
    }
    pub(crate) fn produced_mana(mut self, colors: &str) -> Self {
        self.produced_mana = Some(colors_of(colors));
        self
    }
    pub(crate) fn type_line(mut self, type_line: &str) -> Self {
        self.type_line = Some(type_line.to_string());
        self
    }
    pub(crate) fn rarity(mut self, rarity: &str) -> Self {
        self.rarity = rarity.to_string();
        self
    }
    pub(crate) fn edhrec_rank(mut self, rank: i32) -> Self {
        self.edhrec_rank = Some(rank);
        self
    }
    pub(crate) fn usd(mut self, usd: &str) -> Self {
        self.usd = Some(usd.to_string());
        self
    }
    /// The printing's foil and etched USD prices (no key for one unset).
    pub(crate) fn usd_finished(mut self, foil: Option<&str>, etched: Option<&str>) -> Self {
        self.usd_foil = foil.map(ToString::to_string);
        self.usd_etched = etched.map(ToString::to_string);
        self
    }
    /// The printing's EUR price (no `eur` key when unset).
    pub(crate) fn eur(mut self, eur: &str) -> Self {
        self.eur = Some(eur.to_string());
        self
    }
    pub(crate) fn set(mut self, code: &str, name: &str) -> Self {
        self.set = code.to_string();
        self.set_name = name.to_string();
        self
    }
    /// The printing's collector number (defaults to a unique sequence number).
    pub(crate) fn collector_number(mut self, number: &str) -> Self {
        self.collector_number = number.to_string();
        self
    }
    /// The finishes the printing is sold in (defaults to `["nonfoil"]`).
    pub(crate) fn finishes(mut self, finishes: &[&str]) -> Self {
        self.finishes = finishes.iter().map(ToString::to_string).collect();
        self
    }
    /// Scryfall's set type (defaults to `"expansion"`), e.g. `"memorabilia"`.
    pub(crate) fn set_type(mut self, set_type: &str) -> Self {
        self.set_type = set_type.to_string();
        self
    }
    /// Security stamp on the printing (e.g. "triangle" for Universes Beyond).
    pub(crate) fn stamp(mut self, stamp: &str) -> Self {
        self.security_stamp = Some(stamp.to_string());
        self
    }
    /// Mark this card legal in a format (e.g. `"commander"`). Repeatable.
    pub(crate) fn legal(mut self, format: &str) -> Self {
        self.legalities[format] = json!("legal");
        self
    }
    pub(crate) fn commander_legal(self) -> Self {
        self.legal("commander")
    }
    pub(crate) fn flavor_text(mut self, text: &str) -> Self {
        self.flavor_text = Some(text.to_string());
        self
    }
    pub(crate) fn artist(mut self, artist: &str) -> Self {
        self.artist = Some(artist.to_string());
        self
    }
    pub(crate) fn lang(mut self, lang: &str) -> Self {
        self.lang = lang.to_string();
        self
    }
    pub(crate) fn digital(mut self, digital: bool) -> Self {
        self.digital = digital;
        self
    }
    pub(crate) fn oversized(mut self, oversized: bool) -> Self {
        self.oversized = oversized;
        self
    }
    pub(crate) fn promo(mut self, promo: bool) -> Self {
        self.promo = promo;
        self
    }
    pub(crate) fn content_warning(mut self, warning: bool) -> Self {
        self.content_warning = Some(warning);
        self
    }
    /// A token card (`layout = "token"`); the seeded `card_profiles.is_token`
    /// tracks the layout, so this also flips the `is_token` flag.
    pub(crate) fn token(mut self) -> Self {
        self.layout = "token".to_string();
        self
    }
    /// Mechanical categories (`snake_case`, e.g. `"ramp"`, `"graveyard_hate"`),
    /// written to `card_profiles.card_roles`.
    pub(crate) fn categories(mut self, cats: &[&str]) -> Self {
        self.card_roles = cats.iter().map(ToString::to_string).collect();
        self
    }
    /// Oracle tags (e.g. `"spot-removal"`), written to `card_profiles.oracle_tags`.
    pub(crate) fn oracle_tags(mut self, tags: &[&str]) -> Self {
        self.oracle_tags = tags.iter().map(ToString::to_string).collect();
        self
    }
}

/// Seed `cards` with the given fixtures, write their `card_profiles` rows, and
/// refresh the `latest_cards` / `card_signal_rollup` materialized views (both
/// start empty; the views must be refreshed before any card query, even with
/// zero rows, or Postgres errors that they are unpopulated).
/// Waits until `count` backends in this test's database are waiting on a lock,
/// so a test that holds a lock knows the requests it races have queued behind
/// it before it lets go. Panics after 30 seconds.
pub(crate) async fn wait_for_lock_waiters(pool: &PgPool, count: i64) {
    let mut waiting = 0;
    for _ in 0..1200 {
        waiting = sqlx::query_scalar(
            "SELECT COUNT(*) FROM pg_stat_activity \
             WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if waiting >= count {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert!(
        waiting >= count,
        "{waiting} of {count} requests queued behind the held lock"
    );
}

pub(crate) async fn seed_cards(pool: &PgPool, cards: &[CardFixture]) {
    if !cards.is_empty() {
        let released = NaiveDate::from_ymd_opt(2020, 1, 1).unwrap();
        let mut qb = QueryBuilder::new(
            "INSERT INTO scryfall_data (\
             id, lang, object, layout, oracle_id, \
             prints_search_uri, rulings_uri, scryfall_uri, uri, \
             cmc, color_identity, colors, keywords, legalities, mana_cost, name, \
             oracle_text, power, produced_mana, reserved, toughness, type_line, edhrec_rank, \
             artist, flavor_text, content_warning, \
             border_color, booster, collector_number, digital, finishes, frame, full_art, \
             highres_image, image_status, oversized, prices, promo, rarity, related_uris, \
             released_at, reprint, scryfall_set_uri, set_name, set_search_uri, set_type, \
             set_uri, set, set_id, story_spotlight, textless, variation, security_stamp, \
             all_parts, name_slug, front_slug) ",
        );
        qb.push_values(cards.iter(), |mut b, c| {
            let mut prices = json!({ "usd": c.usd });
            for (key, price) in [
                ("eur", &c.eur),
                ("usd_foil", &c.usd_foil),
                ("usd_etched", &c.usd_etched),
            ] {
                if let Some(price) = price {
                    prices[key] = json!(price);
                }
            }
            // Production stores rarity as the short code ("R"/"C"/…); the SQL
            // rarity filters compare against `to_short_name()`. Storing the long
            // word here would read back fine (try_from accepts both) but silently
            // break those filters, so mirror the real write form.
            let rarity = str::parse::<Rarity>(&c.rarity)
                .map_or_else(|_| c.rarity.clone(), |r| r.to_short_name());
            b.push_bind(c.id)
                .push_bind(c.lang.as_str())
                .push_bind("card")
                .push_bind(c.layout.as_str())
                .push_bind(c.oracle_id)
                .push_bind("https://scryfall.test/prints")
                .push_bind("https://scryfall.test/rulings")
                .push_bind("https://scryfall.test/card")
                .push_bind("https://scryfall.test/uri")
                .push_bind(c.cmc)
                .push_bind(c.color_identity.as_slice())
                .push_bind(c.colors.as_slice())
                .push_bind(c.keywords.as_deref())
                .push_bind(Json(&c.legalities))
                .push_bind(c.mana_cost.as_deref())
                .push_bind(c.name.as_str())
                .push_bind(c.oracle_text.as_deref())
                .push_bind(c.power.as_deref())
                .push_bind(c.produced_mana.as_deref())
                .push_bind(false) // reserved
                .push_bind(c.toughness.as_deref())
                .push_bind(c.type_line.as_deref())
                .push_bind(c.edhrec_rank)
                .push_bind(c.artist.as_deref())
                .push_bind(c.flavor_text.as_deref())
                .push_bind(c.content_warning)
                .push_bind("black") // border_color
                .push_bind(true) // booster
                .push_bind(c.collector_number.as_str())
                .push_bind(c.digital)
                .push_bind(c.finishes.clone())
                .push_bind("2015") // frame
                .push_bind(false) // full_art
                .push_bind(true) // highres_image
                .push_bind("highres_scan") // image_status
                .push_bind(c.oversized)
                .push_bind(Json(prices))
                .push_bind(c.promo)
                .push_bind(rarity)
                .push_bind(Json(json!({}))) // related_uris
                .push_bind(released)
                .push_bind(false) // reprint
                .push_bind("https://scryfall.test/set")
                .push_bind(c.set_name.as_str())
                .push_bind("https://scryfall.test/set-search")
                .push_bind(c.set_type.as_str())
                .push_bind("https://scryfall.test/set-uri")
                .push_bind(c.set.as_str())
                .push_bind(c.set_id)
                .push_bind(false) // story_spotlight
                .push_bind(false) // textless
                .push_bind(false) // variation
                .push_bind(c.security_stamp.clone())
                .push_bind(c.all_parts.clone())
                .push_bind(card_slug(&c.name).map(String::from))
                .push_bind(front_slug(&c.name).map(String::from));
        });
        qb.build().execute(pool).await.unwrap();

        let mut pb = QueryBuilder::new(
            "INSERT INTO card_profiles (scryfall_data_id, is_token, card_roles, oracle_tags) ",
        );
        pb.push_values(cards.iter(), |mut b, c| {
            b.push_bind(c.id)
                .push_bind(c.layout == "token")
                .push_bind(Json(c.card_roles.clone()))
                .push_bind(Json(c.oracle_tags.clone()));
        });
        pb.build().execute(pool).await.unwrap();
    }

    refresh_card_views(pool).await;
}

/// Refresh the card materialized views. Call after mutating
/// `commander_card_signal` in a signal test (`seed_cards` already refreshes).
pub(crate) async fn refresh_card_views(pool: &PgPool) {
    sqlx::query("REFRESH MATERIALIZED VIEW latest_cards")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("REFRESH MATERIALIZED VIEW card_signal_rollup")
        .execute(pool)
        .await
        .unwrap();
}
