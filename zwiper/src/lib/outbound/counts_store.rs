//! Local cache of the public counters (decks created, searches run, cards
//! swiped) that the home and auth screens show.
//!
//! Keeps the last answer zerver gave so a launch with no signal shows the
//! numbers it had rather than rolling digits that never land. Same backends
//! as [`theme_store`]: the keyring on Apple and desktop, a JSON file in
//! Android private storage. Never deleted on logout; the counters are public.
//!
//! [`theme_store`]: crate::outbound::theme_store

use zwipe_core::http::contracts::metrics::HttpPublicMetrics;

use crate::outbound::device_store;

/// Persisting the last public counters across application restarts.
pub trait PersistCounts {
    /// Saves the counters, logging errors instead of returning them.
    fn infallible_save(&self);
    /// Loads the cached counters, returning `None` if not found.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be read or the copy does not parse.
    fn load() -> anyhow::Result<Option<HttpPublicMetrics>>;
    /// Loads the cached counters, logging errors and returning `None` on failure.
    fn infallible_load() -> Option<HttpPublicMetrics>;
}

impl PersistCounts for HttpPublicMetrics {
    fn infallible_save(&self) {
        if let Err(e) = save(self) {
            tracing::error!("failed to save public counters: {e}");
        }
    }

    fn load() -> anyhow::Result<Option<HttpPublicMetrics>> {
        load()
    }

    fn infallible_load() -> Option<HttpPublicMetrics> {
        match Self::load() {
            Ok(counts) => counts,
            Err(e) => {
                tracing::error!("failed to load public counters: {e}");
                None
            }
        }
    }
}

/// Where the counters are kept.
const KEY: device_store::Key = device_store::Key {
    keyring: concat!(env!("CARGO_PKG_NAME"), "-counts"),
    file: "counts.json",
};

/// Stores `counts` as JSON under [`KEY`].
fn save(counts: &HttpPublicMetrics) -> anyhow::Result<()> {
    device_store::save(KEY, &serde_json::to_vec(counts)?)
}

/// The counters stored under [`KEY`], or `None` when none are.
fn load() -> anyhow::Result<Option<HttpPublicMetrics>> {
    Ok(device_store::load(KEY)?
        .map(|bytes| serde_json::from_slice(&bytes))
        .transpose()?)
}
