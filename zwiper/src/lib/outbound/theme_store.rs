//! Local theme persistence.
//!
//! Caches the last-used [`ThemeConfig`](zwipe_core::domain::user::models::theme::ThemeConfig) so pre-auth screens (login, register,
//! verify, reset) render in it before a session loads, instead of the default.
//! The theme can drift (changed on another device), so this is a best-effort
//! "last known" that a live session's settings override.
//!
//! The theme isn't a secret, but this reuses the same backends as [`session`]
//! (keyring on Apple/desktop, a JSON file in Android private storage) to avoid
//! new platform code. Unlike the session, it is never deleted on logout; the
//! whole point is that the login screen keeps the last theme.
//!
//! Beside it sits the server's theme as this device last saw it, which
//! [`zwipe_ui::theme_sync::reconcile`] weighs against a fetched copy so the
//! latest choice wins.
//!
//! [`session`]: crate::outbound::session

use components::ThemeConfig;

use crate::outbound::device_store;

/// Persisting the last-used theme across application restarts.
pub trait PersistTheme {
    /// Saves the theme, logging errors instead of returning them.
    fn infallible_save(&self);
    /// Loads the cached theme, returning `None` if not found. A retired theme
    /// loads as its replacement, and one this build does not have as the
    /// default theme in the same mode.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be read or the copy does not parse.
    fn load() -> anyhow::Result<Option<ThemeConfig>>;
    /// Loads the cached theme, logging errors and returning `None` on failure.
    fn infallible_load() -> Option<ThemeConfig>;
}

/// Which of the two stored themes.
#[derive(Clone, Copy)]
enum Slot {
    /// The theme the app last showed.
    Shown,
    /// The server's theme as this device last saw it.
    Server,
}

impl PersistTheme for ThemeConfig {
    fn infallible_save(&self) {
        if let Err(e) = save(Slot::Shown, self) {
            tracing::error!("failed to save theme: {e}");
        }
    }

    fn load() -> anyhow::Result<Option<ThemeConfig>> {
        Ok(load(Slot::Shown)?.map(ThemeConfig::resolve))
    }

    fn infallible_load() -> Option<ThemeConfig> {
        match Self::load() {
            Ok(theme) => theme,
            Err(e) => {
                tracing::error!("failed to load theme: {e}");
                None
            }
        }
    }
}

/// Records `theme` as the server's copy, as this device saw it last, and
/// logs a failure.
pub fn save_server_seen(theme: &ThemeConfig) {
    if let Err(e) = save(Slot::Server, theme) {
        tracing::error!("failed to save the server's theme: {e}");
    }
}

/// The server's theme as this device last saw it, resolved as
/// [`PersistTheme::load`] resolves the theme. `None` when none was recorded
/// or it cannot be read.
pub fn load_server_seen() -> Option<ThemeConfig> {
    match load(Slot::Server) {
        Ok(theme) => theme.map(ThemeConfig::resolve),
        Err(e) => {
            tracing::error!("failed to load the server's theme: {e}");
            None
        }
    }
}

impl Slot {
    /// Where the slot's theme is kept.
    fn key(self) -> device_store::Key {
        match self {
            Self::Shown => device_store::Key {
                keyring: concat!(env!("CARGO_PKG_NAME"), "-theme"),
                file: "theme.json",
            },
            Self::Server => device_store::Key {
                keyring: concat!(env!("CARGO_PKG_NAME"), "-theme-server"),
                file: "theme_server.json",
            },
        }
    }
}

/// Stores `theme` as JSON in `slot`.
fn save(slot: Slot, theme: &ThemeConfig) -> anyhow::Result<()> {
    device_store::save(slot.key(), &serde_json::to_vec(theme)?)
}

/// The theme stored in `slot`, or `None` when none is.
fn load(slot: Slot) -> anyhow::Result<Option<ThemeConfig>> {
    Ok(device_store::load(slot.key())?
        .map(|bytes| serde_json::from_slice(&bytes))
        .transpose()?)
}
