//! JWT authentication and last-active tracking middleware.

use std::convert::Infallible;
use std::net::{IpAddr, SocketAddr};
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, FromRequestParts, Request, State};
use axum::http::StatusCode;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum::middleware::Next;
use axum::response::Response;
use axum_extra::TypedHeader;
use axum_extra::headers::Authorization;
use axum_extra::headers::authorization::Bearer;
use chrono_tz::Tz;
use tower_governor::GovernorError;
use tower_governor::key_extractor::KeyExtractor;
use uuid::Uuid;
use zwipe_core::domain::Email;
use zwipe_core::domain::auth::models::access_token::{Jwt, UserClaims};
use zwipe_core::domain::auth::models::platform::ClientPlatform;
use zwipe_core::domain::user::username::Username;
use zwipe_core::http::endpoint::TIME_ZONE_HEADER;

use crate::domain::auth::lockout;
use crate::domain::auth::models::access_token::{JwtSecret, JwtValidate};
use crate::domain::auth::ports::AuthService;
use crate::domain::metrics::ports::MetricsService;
use crate::inbound::http::AppState;

/// Axum extractor that enforces JWT authentication.
///
/// Including this in a handler signature means the route requires a valid Bearer token.
/// Extraction flow: `Authorization: Bearer <token>` → parse JWT → validate signature
/// → extract claims.
///
/// Rejects with `400 Bad Request` if the header is missing or malformed,
/// `401 Unauthorized` if the signature is invalid.
#[derive(Debug)]
pub struct AuthenticatedUser {
    /// User ID from JWT claims.
    pub id: Uuid,
    /// Username from JWT claims.
    pub username: Username,
    /// Email from JWT claims.
    pub email: Email,
    /// Client platform from JWT claims, `None` for a token minted without one.
    pub platform: Option<ClientPlatform>,
    /// Refresh token family of the session that minted the token, `None` for
    /// a token minted without one.
    pub family_id: Option<Uuid>,
}

/// Rate-limit key extractor that keys by authenticated user ID from the JWT.
///
/// Used on private routes so each user gets their own rate limit bucket
/// regardless of IP address. Falls back to `UnableToExtractKey` for
/// missing or invalid tokens; the auth middleware rejects those downstream.
#[derive(Debug, Clone)]
pub struct UserIdKeyExtractor {
    jwt_secret: JwtSecret,
}

impl UserIdKeyExtractor {
    /// Creates a new extractor with the given JWT secret for token validation.
    pub fn new(jwt_secret: JwtSecret) -> Self {
        Self { jwt_secret }
    }
}

impl KeyExtractor for UserIdKeyExtractor {
    type Key = Uuid;
    fn extract<T>(
        &self,
        req: &axum::http::Request<T>,
    ) -> Result<Self::Key, tower_governor::errors::GovernorError> {
        let token = req
            .headers()
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(GovernorError::UnableToExtractKey)?;

        let jwt = Jwt::from_str(token).map_err(|e| {
            tracing::debug!(error = %e, "rate limit key: malformed access token");
            GovernorError::UnableToExtractKey
        })?;
        let claims = jwt.validate(&self.jwt_secret).map_err(|e| {
            tracing::debug!(error = %e, "rate limit key: access token failed validation");
            GovernorError::UnableToExtractKey
        })?;

        Ok(claims.user_id)
    }
}

/// Canonical Cloudflare header carrying the true client IP.
const CF_CONNECTING_IP: &str = "cf-connecting-ip";

/// Rate-limit key extractor that keys by the real client IP behind Cloudflare.
///
/// The server runs behind a Cloudflare Tunnel: `cloudflared` proxies every
/// request from `127.0.0.1`, so the TCP peer address is identical for all
/// external clients. `PeerIpKeyExtractor` keys on that peer, which would place
/// the entire internet in a single shared rate-limit bucket; one client could
/// exhaust it and lock everyone out, and per-attacker brute-force throttling
/// wouldn't work at all.
///
/// Cloudflare sets `CF-Connecting-IP` to the true client IP and overwrites any
/// client-supplied value at its edge, so requests arriving through the tunnel
/// can't forge it. The origin is unreachable directly from the public internet
/// (ufw default-deny inbound; only loopback and `tailscale0` are allowed), so
/// the header is trustworthy here.
///
/// That trust rests on zerver binding `127.0.0.1` (`BIND_ADDRESS`), so the only
/// thing that can reach it is `cloudflared` on the same box. Bind it to a
/// public interface and any client can send its own `CF-Connecting-IP`, which
/// lets it pick its rate-limit bucket and login lockout key.
///
/// Falls back to the socket peer IP when the header is absent, i.e. for
/// non-Cloudflare paths (localhost health checks, Tailscale admin access),
/// which are trusted. Real internet traffic always carries the header.
///
/// The key is the address as [`lockout::address_key`] counts it: an IPv6
/// client by its whole /64, so it can't take a fresh bucket per address.
#[derive(Debug, Clone)]
pub struct CfConnectingIpKeyExtractor;

/// The client as a rate limit counts it: [`client_ip`] through [`lockout::address_key`], an IPv6
/// client by its /64 and an IPv4 address written as IPv6 as IPv4. `None` when there is no address.
pub(crate) fn client_key(
    headers: &axum::http::HeaderMap,
    extensions: &axum::http::Extensions,
) -> Option<IpAddr> {
    client_ip(headers, extensions).map(lockout::address_key)
}

/// The real client address: `CF-Connecting-IP` when present, else the socket
/// peer (localhost / Tailscale paths). See [`CfConnectingIpKeyExtractor`] for
/// why the header is trustworthy here.
fn client_ip(
    headers: &axum::http::HeaderMap,
    extensions: &axum::http::Extensions,
) -> Option<IpAddr> {
    headers
        .get(CF_CONNECTING_IP)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<IpAddr>().ok())
        .or_else(|| {
            extensions
                .get::<ConnectInfo<SocketAddr>>()
                .map(|info| info.0.ip())
        })
}

impl KeyExtractor for CfConnectingIpKeyExtractor {
    type Key = IpAddr;

    fn extract<T>(&self, req: &axum::http::Request<T>) -> Result<Self::Key, GovernorError> {
        client_key(req.headers(), req.extensions()).ok_or(GovernorError::UnableToExtractKey)
    }
}

/// Handler extractor for the real client address, resolved the same way as
/// the per-IP rate limit key. Login uses it to key the lockout by address.
///
/// Rejects with `400 Bad Request` only when neither the Cloudflare header nor
/// a socket peer is present, which no served request can hit.
#[derive(Debug)]
pub struct ClientIp(pub IpAddr);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = StatusCode;
    fn from_request_parts(
        parts: &mut Parts,
        _state: &S,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        std::future::ready(
            client_ip(&parts.headers, &parts.extensions)
                .map(Self)
                .ok_or(StatusCode::BAD_REQUEST),
        )
    }
}

/// The time zone the client names in [`TIME_ZONE_HEADER`], `None` when the header is missing
/// or names no zone, which reads as UTC. It is used for the one reply and neither stored nor
/// logged.
#[derive(Debug, Clone, Copy)]
pub struct ViewerZone(pub Option<Tz>);

impl<S: Send + Sync> FromRequestParts<S> for ViewerZone {
    type Rejection = Infallible;
    fn from_request_parts(
        parts: &mut Parts,
        _state: &S,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        let zone = parts
            .headers
            .get(TIME_ZONE_HEADER)
            .and_then(|value| value.to_str().ok())
            .and_then(|name| name.parse().ok());
        std::future::ready(Ok(Self(zone)))
    }
}

impl From<UserClaims> for AuthenticatedUser {
    fn from(value: UserClaims) -> Self {
        Self {
            id: value.user_id,
            username: value.username,
            email: value.email,
            platform: value.platform,
            family_id: value.family_id,
        }
    }
}

/// Debounce window for `users.last_active_at` bumps: at most one DB write
/// per user per window regardless of request volume.
const LAST_ACTIVE_DEBOUNCE: Duration = Duration::from_secs(60);

/// Bumps `users.last_active_at` for authenticated requests, debounced per user.
///
/// Peeks the Bearer token without enforcing it; missing or invalid tokens
/// pass through untouched and are rejected downstream by the
/// `AuthenticatedUser` extractor. The write is fire-and-forget so it never
/// adds latency to the request path. The debounce cache is in-memory and
/// lost on restart, which is fine: the first request after a restart writes.
pub async fn track_last_active(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let user_id = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .and_then(|token| Jwt::from_str(token).ok())
        .and_then(|jwt| jwt.validate(state.auth_service.jwt_secret()).ok())
        .map(|claims| claims.user_id);

    if let Some(user_id) = user_id {
        let due = state
            .last_active_cache
            .get(&user_id)
            .is_none_or(|last| last.elapsed() >= LAST_ACTIVE_DEBOUNCE);
        if due {
            state.last_active_cache.insert(user_id, Instant::now());
            let metrics = Arc::clone(&state.metrics_service);
            tokio::spawn(async move {
                if let Err(e) = metrics.touch_last_active(user_id).await {
                    tracing::warn!(error = ?e, "metrics: touch_last_active failed");
                }
            });
        }
    }

    next.run(request).await
}

impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = StatusCode;
    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let TypedHeader(Authorization(bearer)) =
            TypedHeader::<Authorization<Bearer>>::from_request_parts(parts, state)
                .await
                .map_err(|e| {
                    tracing::debug!(error = %e, "auth: no bearer authorization header");
                    StatusCode::UNAUTHORIZED
                })?;
        let jwt = Jwt::from_str(bearer.token()).map_err(|e| {
            tracing::debug!(error = %e, "auth: malformed access token");
            StatusCode::UNAUTHORIZED
        })?;
        let claims = jwt.validate(state.auth_service.jwt_secret()).map_err(|e| {
            tracing::debug!(error = %e, "auth: access token failed validation");
            StatusCode::UNAUTHORIZED
        })?;

        Ok(AuthenticatedUser::from(claims))
    }
}

/// For a route open to signed-out callers: no `Authorization` header is `None`. A header that is
/// there is checked as on a signed-in route, so a bad or expired token answers 401 and the client
/// refreshes, rather than being served as signed out.
impl axum::extract::OptionalFromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = StatusCode;
    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Option<Self>, Self::Rejection> {
        if !parts.headers.contains_key(AUTHORIZATION) {
            return Ok(None);
        }
        <Self as FromRequestParts<AppState>>::from_request_parts(parts, state)
            .await
            .map(Some)
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};

    use axum::extract::ConnectInfo;
    use tower_governor::key_extractor::KeyExtractor;

    use super::{CF_CONNECTING_IP, CfConnectingIpKeyExtractor};

    fn peer(ip: [u8; 4]) -> ConnectInfo<SocketAddr> {
        ConnectInfo(SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(ip[0], ip[1], ip[2], ip[3])),
            40000,
        ))
    }

    fn request(
        header: Option<&str>,
        peer_ip: Option<ConnectInfo<SocketAddr>>,
    ) -> axum::http::Request<()> {
        let mut builder = axum::http::Request::builder();
        if let Some(h) = header {
            builder = builder.header(CF_CONNECTING_IP, h);
        }
        let mut req = builder.body(()).unwrap();
        if let Some(p) = peer_ip {
            req.extensions_mut().insert(p);
        }
        req
    }

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn uses_cf_connecting_ip_when_present() {
        // Even though the socket peer is loopback (the tunnel), the real
        // client IP from the header must win.
        let req = request(Some("203.0.113.7"), Some(peer([127, 0, 0, 1])));
        let key = CfConnectingIpKeyExtractor.extract(&req).unwrap();
        assert_eq!(key, ip("203.0.113.7"));
    }

    #[test]
    fn distinct_cf_ips_yield_distinct_keys() {
        // The core property: two clients behind the same tunnel peer get
        // separate buckets.
        let a = CfConnectingIpKeyExtractor
            .extract(&request(Some("203.0.113.7"), Some(peer([127, 0, 0, 1]))))
            .unwrap();
        let b = CfConnectingIpKeyExtractor
            .extract(&request(Some("198.51.100.4"), Some(peer([127, 0, 0, 1]))))
            .unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn falls_back_to_peer_when_header_absent() {
        // Non-Cloudflare path (e.g. Tailscale): no header, key off the peer.
        let req = request(None, Some(peer([100, 64, 0, 9])));
        let key = CfConnectingIpKeyExtractor.extract(&req).unwrap();
        assert_eq!(key, ip("100.64.0.9"));
    }

    #[test]
    fn falls_back_to_peer_when_header_garbage() {
        let req = request(Some("not-an-ip"), Some(peer([100, 64, 0, 9])));
        let key = CfConnectingIpKeyExtractor.extract(&req).unwrap();
        assert_eq!(key, ip("100.64.0.9"));
    }

    #[test]
    fn trims_whitespace_in_header() {
        let req = request(Some("  203.0.113.7  "), Some(peer([127, 0, 0, 1])));
        let key = CfConnectingIpKeyExtractor.extract(&req).unwrap();
        assert_eq!(key, ip("203.0.113.7"));
    }

    #[test]
    fn an_ipv6_client_keys_by_its_64_so_rotating_inside_it_gains_nothing() {
        let key = |h: &str| {
            CfConnectingIpKeyExtractor
                .extract(&request(Some(h), Some(peer([127, 0, 0, 1]))))
                .unwrap()
        };
        assert_eq!(
            key("2001:db8:1:2::1"),
            key("2001:db8:1:2:ffff:ffff:ffff:ffff")
        );
        assert_eq!(key("2001:db8:1:2::1"), ip("2001:db8:1:2::"));
        assert_ne!(
            key("2001:db8:1:2::1"),
            key("2001:db8:1:3::1"),
            "the next /64 is another client"
        );
        assert_eq!(
            key("203.0.113.7"),
            ip("203.0.113.7"),
            "an IPv4 address keys as itself"
        );
        assert_eq!(
            key("::ffff:203.0.113.7"),
            ip("203.0.113.7"),
            "an IPv4 address written as IPv6 keys as itself"
        );
    }

    #[test]
    fn errors_when_no_header_and_no_peer() {
        let req = request(None, None);
        assert!(CfConnectingIpKeyExtractor.extract(&req).is_err());
    }
}
