//! The calls that group by day name the device's time zone.

#![expect(
    clippy::unwrap_used,
    reason = "a test: helpers outside #[test] fns unwrap, and a panic is the failure report"
)]
#![cfg(not(target_arch = "wasm32"))]

use std::borrow::Cow;

use reqwest::Url;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use zwipe_client::ZwipeClient;
use zwipe_core::http::endpoint::{Endpoint, Method, TIME_ZONE_HEADER};
use zwipe_core::http::endpoints::deck::SearchDeckCards;
use zwipe_core::http::endpoints::suggestions::{GetActivity, GetHome};

#[derive(Debug)]
struct ByDay;
impl Endpoint for ByDay {
    const METHOD: Method = Method::Get;
    const AUTH: bool = false;
    const TIME_ZONE: bool = true;
    type Request = ();
    type Response = ();
    fn path(&self) -> Cow<'static, str> {
        Cow::Borrowed("/")
    }
}

#[derive(Debug)]
struct Plain;
impl Endpoint for Plain {
    const METHOD: Method = Method::Get;
    const AUTH: bool = false;
    type Request = ();
    type Response = ();
    fn path(&self) -> Cow<'static, str> {
        Cow::Borrowed("/")
    }
}

/// The request `endpoint` sends, in lowercase.
async fn sent<E: Endpoint>(endpoint: E) -> String {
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
        String::from_utf8_lossy(buf.get(..read).unwrap()).to_lowercase()
    });
    let client = ZwipeClient::new(Url::parse(&format!("http://{addr}/")).unwrap());
    client.call(endpoint, None).await.unwrap();
    server.await.unwrap()
}

#[tokio::test]
async fn a_call_that_groups_by_day_names_the_zone() {
    let zone = iana_time_zone::get_timezone().unwrap().to_lowercase();
    let request = sent(ByDay).await;
    assert!(
        request.contains(&format!("{TIME_ZONE_HEADER}: {zone}")),
        "{request:?}"
    );
    let request = sent(Plain).await;
    assert!(!request.contains(TIME_ZONE_HEADER), "{request:?}");
}

#[test]
fn home_and_activity_group_by_day() {
    const {
        assert!(GetHome::TIME_ZONE);
        assert!(GetActivity::TIME_ZONE);
    }
}

#[test]
fn a_decks_swipe_pile_names_the_zone() {
    const {
        assert!(SearchDeckCards::TIME_ZONE);
    }
}
