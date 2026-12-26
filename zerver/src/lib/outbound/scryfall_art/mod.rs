//! Card art for the share preview image, fetched from Scryfall's image host.
//!
//! The commander's art crop is drawn into a shared deck's preview image. One
//! commander's art serves every deck that leads with it, so fetched images are
//! kept in a small in-memory cache by URL.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::Duration;

use axum::body::Bytes;

use crate::outbound::archidekt::USER_AGENT_PRODUCT;

/// The only host art is fetched from, so a stored URL can't point the server
/// anywhere else.
const ART_HOST: &str = "https://cards.scryfall.io/";

/// How long one art fetch may take before the image is drawn without it.
const FETCH_TIMEOUT: Duration = Duration::from_secs(4);

/// Most art images kept in memory. An art crop is 50 to 150 KB.
const CACHE_ENTRIES: usize = 128;

/// Largest image accepted, so a bad response can't take the server's memory.
const MAX_ART_BYTES: usize = 2 * 1024 * 1024;

/// Where art comes from.
#[derive(Debug)]
enum Source {
    /// Scryfall's image host, over this client.
    Scryfall(reqwest::Client),
    /// The same image for every URL, or none: for tests.
    Fixed(Option<Bytes>),
    /// The image each URL maps to, none for any other: for tests.
    ByUrl(HashMap<String, Bytes>),
}

/// Fetches card art by URL, caching what it fetched.
#[derive(Debug)]
pub struct ArtSource {
    source: Source,
    cache: Mutex<VecDeque<(String, Bytes)>>,
}

impl ArtSource {
    /// Art from Scryfall's image host, under a User-Agent that names the
    /// app and `contact_url` (the deployment's public web base URL), as
    /// Scryfall asks.
    pub fn scryfall(contact_url: &str) -> Self {
        let client = reqwest::Client::builder()
            .timeout(FETCH_TIMEOUT)
            .user_agent(format!("{USER_AGENT_PRODUCT} (+{contact_url})"))
            .build()
            .unwrap_or_default();
        Self::with(Source::Scryfall(client))
    }

    /// `image` for every URL, or no art at all when `None`. For tests.
    #[must_use]
    pub fn fixed(image: Option<Bytes>) -> Self {
        Self::with(Source::Fixed(image))
    }

    /// The image each URL in `images` maps to, and none for any other. For
    /// tests that need a different image per card.
    #[must_use]
    pub fn by_url(images: HashMap<String, Bytes>) -> Self {
        Self::with(Source::ByUrl(images))
    }

    fn with(source: Source) -> Self {
        Self {
            source,
            cache: Mutex::new(VecDeque::new()),
        }
    }

    /// The image at `url`, or `None` when it isn't on Scryfall's image host,
    /// the fetch fails or times out, or the image is too large. A failure is
    /// logged and not cached, so the next request tries again.
    pub async fn fetch(&self, url: &str) -> Option<Bytes> {
        match &self.source {
            Source::Fixed(image) => image.clone(),
            Source::ByUrl(images) => images.get(url).cloned(),
            Source::Scryfall(client) => {
                if !url.starts_with(ART_HOST) {
                    return None;
                }
                if let Some(hit) = self.cached(url) {
                    return Some(hit);
                }
                let image = download(client, url).await?;
                self.remember(url, image.clone());
                Some(image)
            }
        }
    }

    fn cached(&self, url: &str) -> Option<Bytes> {
        let cache = self.cache.lock().ok()?;
        cache.iter().find(|(u, _)| u == url).map(|(_, b)| b.clone())
    }

    fn remember(&self, url: &str, image: Bytes) {
        let Ok(mut cache) = self.cache.lock() else {
            return;
        };
        if cache.len() >= CACHE_ENTRIES {
            cache.pop_front();
        }
        cache.push_back((url.to_owned(), image));
    }
}

/// One GET of `url`, its body when it succeeds and fits.
async fn download(client: &reqwest::Client, url: &str) -> Option<Bytes> {
    let response = match client.get(url).send().await {
        Ok(response) if response.status().is_success() => response,
        Ok(response) => {
            tracing::warn!(status = %response.status(), url, "share preview art fetch refused");
            return None;
        }
        Err(e) => {
            tracing::warn!(error = %e, url, "share preview art fetch failed");
            return None;
        }
    };
    read_capped(response, url).await
}

/// The body of `response`, or `None` when it is larger than `MAX_ART_BYTES`
/// or the read fails. Reading stops at the cap, whatever size the response
/// declares.
async fn read_capped(mut response: reqwest::Response, url: &str) -> Option<Bytes> {
    let declared = response.content_length();
    if declared.is_some_and(|len| usize::try_from(len).map_or(true, |len| len > MAX_ART_BYTES)) {
        tracing::warn!(declared, url, "share preview art too large");
        return None;
    }
    let mut body = Vec::new();
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) if body.len().saturating_add(chunk.len()) > MAX_ART_BYTES => {
                tracing::warn!(cap = MAX_ART_BYTES, url, "share preview art too large");
                return None;
            }
            Ok(Some(chunk)) => body.extend_from_slice(&chunk),
            // Boxed so the cache doesn't hold the spare capacity.
            Ok(None) => return Some(Bytes::from(body.into_boxed_slice())),
            Err(e) => {
                tracing::warn!(error = %e, url, "share preview art read failed");
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;

    use super::*;

    /// How much one write of the test server sends.
    const PIECE: usize = 64 * 1024;

    /// A reply far past the cap, and past what socket buffers can hold.
    const HUGE: usize = 20 * MAX_ART_BYTES;

    /// Serves one reply of `size` bytes in pieces, naming `declared` as its
    /// Content-Length when there is one. Returns the image's URL, and a task
    /// that ends with the bytes sent before the client went away.
    async fn serve(size: usize, declared: Option<usize>) -> (String, JoinHandle<usize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/art.jpg", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                assert_ne!(socket.read_buf(&mut request).await.unwrap(), 0);
            }
            let length = declared.map_or_else(String::new, |n| format!("Content-Length: {n}\r\n"));
            let head = format!("HTTP/1.1 200 OK\r\nConnection: close\r\n{length}\r\n");
            socket.write_all(head.as_bytes()).await.unwrap();
            let mut sent = 0;
            while sent < size {
                let piece = vec![b'x'; PIECE.min(size.saturating_sub(sent))];
                if socket.write_all(&piece).await.is_err() {
                    break;
                }
                sent = sent.saturating_add(piece.len());
            }
            sent
        });
        (url, server)
    }

    /// What `download` makes of that reply, and the bytes the server sent.
    async fn download_from(size: usize, declared: Option<usize>) -> (Option<Bytes>, usize) {
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let (url, server) = serve(size, declared).await;
        let image = download(&client, &url).await;
        (image, server.await.unwrap())
    }

    #[tokio::test]
    async fn a_declared_size_over_the_cap_is_refused_unread() {
        let (image, sent) = download_from(HUGE, Some(HUGE)).await;
        assert!(image.is_none());
        assert!(sent < HUGE / 2, "the server sent {sent} of {HUGE} bytes");
    }

    #[tokio::test]
    async fn an_undeclared_size_stops_being_read_at_the_cap() {
        let (image, sent) = download_from(HUGE, None).await;
        assert!(image.is_none());
        assert!(sent < HUGE / 2, "the server sent {sent} of {HUGE} bytes");
    }

    #[tokio::test]
    async fn an_image_of_exactly_the_cap_passes_and_one_byte_more_does_not() {
        for declares in [true, false] {
            for (size, passes) in [(MAX_ART_BYTES, true), (MAX_ART_BYTES + 1, false)] {
                let (image, _) = download_from(size, declares.then_some(size)).await;
                let want = passes.then_some(size);
                assert_eq!(
                    image.map(|b| b.len()),
                    want,
                    "size {size}, declared {declares}"
                );
            }
        }
    }

    #[tokio::test]
    async fn a_read_that_fails_midway_gives_no_image() {
        let (image, _) = download_from(PIECE, Some(2 * PIECE)).await;
        assert!(image.is_none());
    }

    #[tokio::test]
    async fn a_fixed_source_answers_every_url() {
        let art = ArtSource::fixed(Some(Bytes::from_static(b"art")));
        assert_eq!(
            art.fetch("https://example.com/x").await.as_deref(),
            Some(&b"art"[..])
        );
        assert_eq!(ArtSource::fixed(None).fetch("any").await, None);
    }

    #[tokio::test]
    async fn art_only_comes_from_scryfalls_image_host() {
        let art = ArtSource::scryfall("test");
        assert_eq!(art.fetch("https://example.com/art.jpg").await, None);
        assert_eq!(art.fetch("http://cards.scryfall.io/art.jpg").await, None);
    }

    #[test]
    fn the_cache_keeps_the_newest_entries() {
        let art = ArtSource::fixed(None);
        for i in 0..=CACHE_ENTRIES {
            art.remember(&format!("u{i}"), Bytes::from_static(b"x"));
        }
        assert!(art.cached("u0").is_none(), "the oldest left");
        assert!(art.cached(&format!("u{CACHE_ENTRIES}")).is_some());
    }
}
