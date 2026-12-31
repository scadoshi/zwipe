//! HTTP API client for backend communication.
//!
//! Provides the [`ZwipeClient`] struct and sub-modules for each API domain:
//! authentication, cards, decks, deck cards, and user management.

/// Authentication endpoints (login, logout, register, refresh).
pub mod auth;
/// The one place an API request is built, sent and decoded.
pub mod call;
/// Card data endpoints (search, get, types, artists, sets, languages).
pub mod card;
/// Changelog endpoint (release history).
pub mod changelog;
/// Deck CRUD operations.
pub mod deck;
/// Deck-card relationship operations (add/remove cards from decks).
pub mod deck_card;
/// Client-side error type (transport failures + wire-error decoding).
pub mod error;
/// User metrics operations.
pub mod metrics;
/// Suggested commanders and their dismissals.
pub mod suggestions;
/// Tune: its status, a deck's cuts and what the player did with each.
pub mod tune;
/// User profile operations.
pub mod user;
/// Client version gate operations.
pub mod version;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

pub use error::ClientError;
use reqwest::{Client, Url};
use uuid::Uuid;
use zwipe_core::domain::card::Card;

/// HTTP client for the ZWIPE backend API.
///
/// The base URL arrives at construction: the crate reads no environment and
/// owns no default, so each app supplies the value the way it already sources
/// it (zwiper from its `.env`, zite from a const).
#[derive(Debug, Clone)]
pub struct ZwipeClient {
    /// The underlying HTTP client.
    client: Client,
    /// Scheme, host and port every request path is joined onto.
    base_url: Url,
    /// The cards fetched so far by printing id, shared by every clone, so a card two screens
    /// show (a deck's commander on its page and on Edit) comes from the server once a session.
    /// It never evicts, and a poisoned lock leaves it unused, so it suits a handful of cards a
    /// session, not a bulk fetch.
    cards: Arc<Mutex<HashMap<Uuid, Card>>>,
}

/// Longest a request may take end to end. A stalled socket otherwise holds
/// the refresh single-flight lock, and with it every authenticated call,
/// until the OS gives up on it.
#[cfg(not(target_arch = "wasm32"))]
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// How long an idle connection stays in the pool. Cloudflare's edge keeps one for 400 seconds,
/// but a phone's network can drop an idle socket well before that, and a dropped one only shows
/// when the next request fails on it.
#[cfg(not(target_arch = "wasm32"))]
const POOL_IDLE_TIMEOUT: Duration = Duration::from_secs(30);

impl ZwipeClient {
    /// Builds a client pointed at `base_url`.
    #[must_use]
    pub fn new(base_url: Url) -> Self {
        Self {
            client: build_client(),
            base_url,
            cards: Arc::default(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[expect(
    clippy::expect_used,
    reason = "a builder with only timeouts set has nothing to fail on"
)]
fn build_client() -> Client {
    Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .pool_idle_timeout(POOL_IDLE_TIMEOUT)
        .build()
        .expect("reqwest client with only timeouts set always builds")
}

/// The browser's fetch has no client-wide timeout; the page's own navigation
/// and the server's 30-second timeout bound a request there.
#[cfg(target_arch = "wasm32")]
fn build_client() -> Client {
    Client::new()
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use zwipe_core::http::endpoint::Endpoint;

    use super::deck::search_deck_cards::SEARCH_TIMEOUT;
    use super::*;

    #[tokio::test]
    async fn native_client_asks_for_gzip_and_brotli() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0_u8; 4096];
            let read = socket.read(&mut buf).await.unwrap();
            socket
                .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .await
                .unwrap();
            String::from_utf8_lossy(&buf[..read]).to_lowercase()
        });

        build_client()
            .get(format!("http://{addr}/"))
            .send()
            .await
            .unwrap();
        let request = server.await.unwrap();
        let accept = request
            .lines()
            .find_map(|line| line.strip_prefix("accept-encoding:"))
            .unwrap_or_default();

        assert!(accept.contains("gzip"), "request {request:?}");
        assert!(accept.contains("br"), "request {request:?}");
    }

    #[tokio::test]
    async fn a_call_within_a_timeout_gives_up_on_a_server_that_never_answers() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        // Accepts, reads the request, and never answers: a dead mobile link.
        let _server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0_u8; 4096];
            let _ = socket.read(&mut buf).await;
            tokio::time::sleep(Duration::from_secs(60)).await;
        });
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());

        let started = std::time::Instant::now();
        let result = client
            .call_within(
                zwipe_core::http::endpoints::card::GetPrintings(uuid::Uuid::nil()),
                None,
                Duration::from_millis(300),
            )
            .await;

        assert!(
            matches!(result, Err(ClientError::Network(_))),
            "a timed-out call is a network error: {result:?}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "gave up after {:?}",
            started.elapsed()
        );
    }

    /// A signed-in session for calls that need one.
    #[expect(
        clippy::unwrap_used,
        reason = "a test helper: a fixed session always parses"
    )]
    fn session() -> zwipe_core::domain::auth::models::session::Session {
        serde_json::from_value(serde_json::json!({
                "user": {
                    "id": "00000000-0000-0000-0000-000000000001",
                    "username": "scotty",
                    "email": "scotty@zwipe.net",
                    "email_verified_at": null,
                },
                "access_token": {"value": "aGVhZA.cGF5bG9hZA.c2ln", "expires_at": "2030-01-01T01:00:00Z"},
                "refresh_token": {"value": "r", "expires_at": "2030-01-15T00:00:00Z"},
                "settings": zwipe_core::domain::user::UserSettings::default(),
            }))
            .unwrap()
    }

    /// A server whose first connection answers one request, then takes the next and drops the
    /// socket without answering, as a link that went stale while the pool held it; every later
    /// connection answers. Answers with how many connections it took.
    #[expect(
        clippy::unwrap_used,
        reason = "a test helper: a socket error fails the test"
    )]
    async fn stale_after_one(listener: TcpListener) -> usize {
        const OK: &[u8] =
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n[]";
        let mut buf = vec![0_u8; 8192];
        let (mut first, _) = listener.accept().await.unwrap();
        let _ = first.read(&mut buf).await.unwrap();
        first.write_all(OK).await.unwrap();
        let _ = first.read(&mut buf).await;
        drop(first);
        let mut taken: usize = 1;
        while let Ok(Ok((mut next, _))) =
            tokio::time::timeout(Duration::from_millis(500), listener.accept()).await
        {
            taken = taken.saturating_add(1);
            if next.read(&mut buf).await.unwrap_or(0) > 0 {
                next.write_all(OK).await.unwrap();
            }
        }
        taken
    }

    #[tokio::test]
    async fn a_get_on_a_stale_pooled_connection_goes_again_on_a_fresh_one() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(stale_after_one(listener));
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());
        let printings = || zwipe_core::http::endpoints::card::GetPrintings(uuid::Uuid::nil());

        client.call(printings(), None).await.unwrap();
        let again = client.call(printings(), None).await;

        assert!(again.is_ok(), "the GET goes again: {again:?}");
        assert_eq!(server.await.unwrap(), 2, "on one fresh connection");
    }

    #[tokio::test]
    async fn a_write_on_a_stale_pooled_connection_is_not_sent_twice() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(stale_after_one(listener));
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());

        client
            .call(
                zwipe_core::http::endpoints::card::GetPrintings(uuid::Uuid::nil()),
                None,
            )
            .await
            .unwrap();
        let share = client
            .call(
                zwipe_core::http::endpoints::deck::ShareDeck(uuid::Uuid::nil()),
                Some(&session()),
            )
            .await;

        assert!(
            matches!(share, Err(ClientError::Network(_))),
            "a write fails rather than risk landing twice: {share:?}"
        );
        assert_eq!(server.await.unwrap(), 1, "and opens no second connection");
    }

    /// A server whose first request is read and then dropped without an answer, as when the
    /// browser aborts a fetch after it went out or a phone network loses the reply; every later
    /// request answers `204 No Content`. Answers with how many requests reached it.
    #[expect(
        clippy::unwrap_used,
        reason = "a test helper: a socket error fails the test"
    )]
    async fn loses_the_first_reply(listener: TcpListener) -> usize {
        const NO_CONTENT: &[u8] = b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n";
        let mut buf = vec![0_u8; 8192];
        let (mut first, _) = listener.accept().await.unwrap();
        let _ = first.read(&mut buf).await.unwrap();
        drop(first);
        let mut seen: usize = 1;
        while let Ok(Ok((mut next, _))) =
            tokio::time::timeout(Duration::from_millis(500), listener.accept()).await
        {
            if next.read(&mut buf).await.unwrap_or(0) > 0 {
                seen = seen.saturating_add(1);
                next.write_all(NO_CONTENT).await.unwrap();
            }
        }
        seen
    }

    /// Sends `endpoint` to a server that loses its first reply, and answers with what the call
    /// returned and how many requests the server saw.
    #[expect(
        clippy::unwrap_used,
        reason = "a test helper: a socket error fails the test"
    )]
    async fn sent_through_a_lost_reply<E: Endpoint>(endpoint: E) -> (Result<(), String>, usize) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(loses_the_first_reply(listener));
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());
        let result = client
            .call(endpoint, Some(&session()))
            .await
            .map(|_| ())
            .map_err(|e| format!("{e:?}"));
        (result, server.await.unwrap())
    }

    #[tokio::test]
    async fn a_write_that_sets_a_value_goes_once_more_when_its_reply_is_lost() {
        use zwipe_core::http::contracts::deck_card::HttpPatchDeckCard;
        use zwipe_core::http::endpoints::deck::UpdateDeckCard;

        let patch = UpdateDeckCard(
            uuid::Uuid::nil(),
            uuid::Uuid::nil(),
            HttpPatchDeckCard::new(Some(3), None),
        );
        let (result, seen) = sent_through_a_lost_reply(patch).await;
        assert!(
            !result.as_ref().is_err_and(|e| e.starts_with("Network")),
            "the call ends on the repeat's answer, not the lost one: {result:?}"
        );
        assert_eq!(seen, 2, "sent once more, and only once");
    }

    #[tokio::test]
    async fn a_create_or_clone_goes_once_even_with_its_own_id_since_a_lost_reply_is_looked_up() {
        use zwipe_core::http::contracts::deck::{HttpCloneDeck, HttpCreateDeckProfile};
        use zwipe_core::http::endpoints::deck::{CloneDeck, CreateDeck};

        let id = Some(uuid::Uuid::from_u128(7));
        let create = CreateDeck(HttpCreateDeckProfile::builder("Krenko").id(id).build());
        let (result, seen) = sent_through_a_lost_reply(create).await;
        assert!(
            result.as_ref().is_err_and(|e| e.starts_with("Network")),
            "the lost reply reaches the read-back: {result:?}"
        );
        assert_eq!(seen, 1, "a create is sent once");

        let clone = CloneDeck(
            uuid::Uuid::nil(),
            HttpCloneDeck {
                new_name: "Krenko copy".to_owned(),
                id,
            },
        );
        let (result, seen) = sent_through_a_lost_reply(clone).await;
        assert!(
            result.as_ref().is_err_and(|e| e.starts_with("Network")),
            "{result:?}"
        );
        assert_eq!(seen, 1, "a clone is sent once");
    }

    #[tokio::test]
    async fn a_write_that_adds_goes_once_when_its_reply_is_lost() {
        use zwipe_core::http::contracts::deck_card::HttpCreateDeckCard;
        use zwipe_core::http::endpoints::deck::CreateDeckCard;

        let add = CreateDeckCard(
            uuid::Uuid::nil(),
            HttpCreateDeckCard {
                scryfall_data_id: uuid::Uuid::nil().to_string(),
                oracle_id: uuid::Uuid::nil().to_string(),
                quantity: 1,
                board: None,
                mvp_at: None,
                finish: None,
            },
        );
        let (result, seen) = sent_through_a_lost_reply(add).await;
        assert!(
            result.as_ref().is_err_and(|e| e.starts_with("Network")),
            "{result:?}"
        );
        assert_eq!(seen, 1);
    }

    #[tokio::test]
    async fn a_repeatable_write_that_times_out_is_not_sent_again() {
        use zwipe_core::http::contracts::deck_card::HttpPatchDeckCard;
        use zwipe_core::http::endpoints::deck::UpdateDeckCard;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        // Reads every request and never answers.
        let server = tokio::spawn(async move {
            let mut seen: usize = 0;
            let mut held = Vec::new();
            while let Ok(Ok((mut socket, _))) =
                tokio::time::timeout(Duration::from_secs(2), listener.accept()).await
            {
                let mut buf = vec![0_u8; 8192];
                if socket.read(&mut buf).await.unwrap_or(0) > 0 {
                    seen = seen.saturating_add(1);
                }
                held.push(socket);
            }
            seen
        });
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());
        let patch = UpdateDeckCard(
            uuid::Uuid::nil(),
            uuid::Uuid::nil(),
            HttpPatchDeckCard::new(Some(3), None),
        );

        let result = client
            .call_within(patch, Some(&session()), Duration::from_millis(200))
            .await;

        assert!(matches!(result, Err(ClientError::Network(_))), "{result:?}");
        assert_eq!(
            server.await.unwrap(),
            1,
            "a call past its own time limit isn't doubled"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_deck_card_search_gives_up_on_a_server_that_never_answers() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        // Accepts, reads the request, and never answers.
        let _server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0_u8; 8192];
            let _ = socket.read(&mut buf).await;
            tokio::time::sleep(Duration::from_secs(3600)).await;
        });
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());
        let mut filter =
            zwipe_core::domain::card::search_card::card_filter::builder::CardQueryBuilder::default(
            );
        filter.set_name_contains("elf");
        let query = filter.build().unwrap();
        let session = session();

        let started = tokio::time::Instant::now();
        let result = client
            .search_deck_cards(
                uuid::Uuid::nil(),
                &query,
                zwipe_core::http::contracts::card::UniversesBeyond::FollowSetting,
                &session,
            )
            .await;

        assert!(
            matches!(result, Err(ClientError::Network(_))),
            "a stalled search is a network error: {result:?}"
        );
        assert!(
            started.elapsed() <= SEARCH_TIMEOUT.saturating_add(Duration::from_secs(1)),
            "gave up after {:?}, past the search's {SEARCH_TIMEOUT:?}",
            started.elapsed()
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_run_reading_gives_up_on_a_server_that_never_answers() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        // Accepts, reads the request, and never answers.
        let _server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0_u8; 8192];
            let _ = socket.read(&mut buf).await;
            tokio::time::sleep(Duration::from_secs(3600)).await;
        });
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());
        let session = session();

        let started = tokio::time::Instant::now();
        let result = client.tune_run(uuid::Uuid::nil(), &session).await;

        assert!(
            matches!(result, Err(ClientError::Network(_))),
            "a stalled reading is a network error: {result:?}"
        );
        assert!(
            started.elapsed() <= Duration::from_secs(11),
            "gave up after {:?}",
            started.elapsed()
        );
    }

    #[tokio::test]
    async fn asking_for_adds_posts_to_the_deck_and_reads_the_run_to_follow() {
        use zwipe_core::http::contracts::tune::HttpTuneCuts;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (deck, run) = (Uuid::from_u128(7), Uuid::from_u128(8));
        let body = serde_json::json!({"outcome": "running", "run_id": run, "runs_left": 2});
        let server = tokio::spawn(scripted(
            listener,
            vec![Answer::Reply("200 OK", body.to_string())],
        ));
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());

        let answer = client.tune_adds(deck, &session()).await.unwrap();

        assert_eq!(
            answer,
            HttpTuneCuts::Running {
                run_id: run,
                runs_left: 2
            }
        );
        let requests = server.await.unwrap();
        assert_eq!(requests.len(), 1, "{requests:?}");
        let asked = requests[0].lines().next().unwrap();
        assert_eq!(asked, format!("POST /api/deck/{deck}/tune/adds HTTP/1.1"));
    }

    /// How a scripted server meets one request: drops the connection without answering, as a
    /// reply lost on the way back, or answers with a status and a JSON body.
    enum Answer {
        Lost,
        Reply(&'static str, String),
    }

    /// One request off `socket`: its head and its body, whole.
    #[expect(
        clippy::unwrap_used,
        clippy::indexing_slicing,
        reason = "a test helper: a malformed request fails the test"
    )]
    async fn read_request(socket: &mut tokio::net::TcpStream) -> String {
        let mut seen = Vec::new();
        let mut buf = vec![0_u8; 8192];
        loop {
            let read = socket.read(&mut buf).await.unwrap();
            seen.extend_from_slice(&buf[..read]);
            let text = String::from_utf8_lossy(&seen).to_string();
            if let Some(end) = text.find("\r\n\r\n") {
                let length = text[..end]
                    .lines()
                    .find_map(|line| {
                        line.to_lowercase()
                            .strip_prefix("content-length:")
                            .map(|n| n.trim().parse::<usize>().unwrap())
                    })
                    .unwrap_or(0);
                if seen.len() >= end.saturating_add(4).saturating_add(length) || read == 0 {
                    return text;
                }
            } else if read == 0 {
                return text;
            }
        }
    }

    /// A server that meets one request per connection with each of `answers` in turn, then
    /// answers with every request it read.
    #[expect(
        clippy::unwrap_used,
        reason = "a test helper: a socket error fails the test"
    )]
    async fn scripted(listener: TcpListener, answers: Vec<Answer>) -> Vec<String> {
        let mut requests = Vec::new();
        for answer in answers {
            let Ok(Ok((mut socket, _))) =
                tokio::time::timeout(Duration::from_secs(2), listener.accept()).await
            else {
                break;
            };
            requests.push(read_request(&mut socket).await);
            if let Answer::Reply(status, body) = answer {
                let reply = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).await.unwrap();
            }
        }
        while let Ok(Ok((mut socket, _))) =
            tokio::time::timeout(Duration::from_millis(300), listener.accept()).await
        {
            requests.push(read_request(&mut socket).await);
        }
        requests
    }

    /// The deck id a create or clone request carried in its body.
    #[expect(
        clippy::unwrap_used,
        clippy::indexing_slicing,
        reason = "a test helper: a body without an id fails the test"
    )]
    fn sent_id(request: &str) -> Uuid {
        let body = request.split("\r\n\r\n").nth(1).unwrap();
        let json: serde_json::Value = serde_json::from_str(body).unwrap();
        json["id"].as_str().unwrap().parse().unwrap()
    }

    /// A deck profile as the server writes it, with id `id`.
    fn profile_json(id: Uuid) -> String {
        serde_json::json!({
            "id": id, "name": "Krenko", "user_id": "00000000-0000-0000-0000-000000000001",
            "commander_id": null, "partner_commander_id": null, "background_id": null,
            "signature_spell_id": null, "commander_name": null, "partner_commander_name": null,
            "background_name": null, "signature_spell_name": null, "commander_art_url": null,
            "partner_commander_art_url": null, "background_art_url": null,
            "signature_spell_art_url": null, "format": null, "tags": [], "power_level": null,
            "other_tags": [], "oracle_tags": [], "land_target": null, "price_target": null,
            "price_target_currency": null, "share_token": null, "card_count": 0,
            "color_identity": [], "updated_at": "2026-11-18T18:10:45.746246Z",
        })
        .to_string()
    }

    fn create_body() -> zwipe_core::http::contracts::deck::HttpCreateDeckProfile {
        zwipe_core::http::contracts::deck::HttpCreateDeckProfile::builder("Krenko").build()
    }

    #[tokio::test]
    async fn each_create_goes_out_under_a_fresh_random_deck_id() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let first = Uuid::from_u128(1);
        let server = tokio::spawn(scripted(
            listener,
            vec![
                Answer::Reply("201 Created", profile_json(first)),
                Answer::Reply("201 Created", profile_json(first)),
            ],
        ));
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());

        client
            .create_deck_profile(&create_body(), &session())
            .await
            .unwrap();
        client
            .create_deck_profile(&create_body(), &session())
            .await
            .unwrap();

        let requests = server.await.unwrap();
        assert_eq!(requests.len(), 2, "{requests:?}");
        let (a, b) = (sent_id(&requests[0]), sent_id(&requests[1]));
        assert_ne!(a, b, "two taps, two ids");
        assert_eq!(a.get_version_num(), 4, "a random id, not a timestamped one");
    }

    #[tokio::test]
    async fn a_create_whose_reply_is_lost_answers_the_deck_it_made() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel::<Uuid>();
        // The create lands but its reply is lost; the lookup by id finds the deck.
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let create = read_request(&mut socket).await;
            let id = sent_id(&create);
            drop(socket);
            tx.send(id).unwrap();
            let (mut socket, _) = listener.accept().await.unwrap();
            let lookup = read_request(&mut socket).await;
            let body = profile_json(id);
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
            lookup
        });
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());

        let created = client.create_deck_profile(&create_body(), &session()).await;

        let id = rx.await.unwrap();
        let lookup = server.await.unwrap();
        assert!(
            lookup.starts_with(&format!(
                "GET {} ",
                zwipe_core::http::paths::deck_profile_route(id)
            )),
            "the lookup asks for the id the create sent: {lookup}"
        );
        assert_eq!(created.unwrap().id, id, "found means created");
    }

    #[tokio::test]
    async fn a_create_whose_reply_is_lost_and_did_not_land_answers_the_network_error() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(scripted(
            listener,
            vec![
                Answer::Lost,
                Answer::Reply(
                    "404 Not Found",
                    r#"{"message":"deck not found"}"#.to_owned(),
                ),
            ],
        ));
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());

        let created = client.create_deck_profile(&create_body(), &session()).await;

        assert!(
            matches!(created, Err(ClientError::Network(_))),
            "not found means the create didn't land: {created:?}"
        );
        let requests = server.await.unwrap();
        assert_eq!(requests.len(), 2, "one create, one lookup: {requests:?}");
        assert!(
            requests[1].contains(&sent_id(&requests[0]).to_string()),
            "{requests:?}"
        );
    }

    #[tokio::test]
    async fn a_create_the_server_answers_with_an_error_is_not_looked_up() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(scripted(
            listener,
            vec![Answer::Reply(
                "409 Conflict",
                r#"{"message":"deck name taken"}"#.to_owned(),
            )],
        ));
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());

        let created = client.create_deck_profile(&create_body(), &session()).await;

        assert!(
            matches!(created, Err(ClientError::Conflict(_))),
            "{created:?}"
        );
        assert_eq!(server.await.unwrap().len(), 1, "no lookup");
    }

    #[tokio::test]
    async fn a_clone_whose_reply_is_lost_answers_the_copy_it_made() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let clone = read_request(&mut socket).await;
            let id = sent_id(&clone);
            drop(socket);
            let (mut socket, _) = listener.accept().await.unwrap();
            let _lookup = read_request(&mut socket).await;
            let body = profile_json(id);
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
            id
        });
        let client = ZwipeClient::new(Url::parse(&format!("http://{addr}")).unwrap());
        let body = zwipe_core::http::contracts::deck::HttpCloneDeck {
            new_name: "Krenko copy".to_owned(),
            id: None,
        };

        let cloned = client
            .clone_deck(Uuid::from_u128(7), &body, &session())
            .await;

        let id = server.await.unwrap();
        assert_eq!(cloned.unwrap().deck_id, id, "found means cloned");
    }
}
