//! Scryfall HTTP requests: a `RequestBuilder` that always carries the
//! User-Agent and Accept headers Scryfall expects.

use reqwest::header::{ACCEPT, USER_AGENT};
use reqwest::{Client, RequestBuilder, Response};

// == request constants ==
pub(super) const USER_AGENT_VALUE: &str = "zwipe/0.0";
pub(super) const ACCEPT_VALUE: &str = "*/*";
pub(super) const SCRYFALL_API_BASE: &str = "https://api.scryfall.com";

// == helpers ==

/// A `RequestBuilder` pre-set with the headers Scryfall expects.
#[derive(Debug)]
pub(super) struct ScryfallRequest(RequestBuilder);

impl ScryfallRequest {
    /// Builds a GET request carrying the Scryfall headers.
    pub(super) fn get(client: &Client, full_url: &str) -> Self {
        Self(
            client
                .get(full_url)
                .header(USER_AGENT, USER_AGENT_VALUE)
                .header(ACCEPT, ACCEPT_VALUE),
        )
    }
    /// Sends the request.
    pub(super) async fn send(self) -> Result<Response, reqwest::Error> {
        self.0.send().await
    }
}
