//! The shared API client, pointed at zwipe.net's backend.
//!
//! zite calls the same endpoints zwiper does, described once in
//! `zwipe-core`'s `Endpoint` impls and sent by `zwipe-client`. Nothing here
//! builds a URL or a request by hand.

use std::sync::OnceLock;

use reqwest::Url;
use zwipe_client::ZwipeClient;

use crate::API_BASE;

/// The process-wide client. Cheap to clone; reqwest pools connections.
#[expect(
    clippy::unwrap_used,
    reason = "API_BASE is a compile-time const: a value that fails to parse breaks every \
              build's first page load, a build bug rather than a runtime condition"
)]
pub(crate) fn client() -> ZwipeClient {
    static CLIENT: OnceLock<ZwipeClient> = OnceLock::new();
    CLIENT
        .get_or_init(|| ZwipeClient::new(Url::parse(API_BASE).unwrap()))
        .clone()
}

/// What the build prerenders each per-token page with in place of a link's token.
pub(crate) const SHELL_TOKEN: &str = "_shell";

/// Returns in the browser once `token` is the link's own, and never otherwise. The build
/// prerenders each per-token page once for every link, and the browser's first render repeats that
/// one, stand-in included; the link's token comes with the next render. A page asks again for each
/// token it is given, so only the link's own reaches the API.
pub(crate) async fn link_token(token: &str) {
    if cfg!(not(target_arch = "wasm32")) || token == SHELL_TOKEN {
        std::future::pending::<()>().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_api_base_parses_as_a_url() {
        assert!(
            Url::parse(API_BASE).is_ok(),
            "API_BASE is not a url: {API_BASE}"
        );
    }
}
