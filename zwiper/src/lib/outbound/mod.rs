//! External service integrations (session management, platform storage).
//!
//! Handles communication with external services from the frontend:
//! - **Session**: User session and authentication state management

/// Android private-storage path resolution, shared by `session` + `theme_store`.
#[cfg(target_os = "android")]
pub mod android_fs;
/// AES-GCM sealing under an Android Keystore key, for the session file.
#[cfg(target_os = "android")]
pub mod android_keystore;
/// The home-screen icon, switched between the per-theme alternates.
pub mod app_icon;
/// The deck cards screen's List | Stacks choice, kept across launches.
pub mod cards_view_store;
/// Text put on the clipboard.
pub mod clipboard;
/// Whether the home hero shows everyone's counts or the user's own.
pub mod count_scope_store;
/// Local cache of the public counters so a launch without signal still shows them.
pub mod counts_store;
/// Crash capture: panic hook writes to disk, next launch posts + clears.
pub mod crash_store;
/// Small values kept across launches: the keyring on Apple and desktop, a file on Android.
pub mod device_store;
/// The web view's top scroll edge effect, hidden.
pub mod edge_effect;
/// The Font pick, kept across launches.
pub mod font_store;
/// The places of the hand Home last dealt, kept across launches.
pub mod hand_places_store;
/// Platform credential entry (keyring-core over each platform's own store),
/// shared by `session` + `theme_store`.
#[cfg(not(target_os = "android"))]
pub mod keyring_entry;
/// The commander maybeboard's sort, kept across launches.
pub mod maybeboard_sort_store;
/// Open a URL with the OS default handler (browser, mail app, etc.).
pub mod open_url;
/// Settings changes sent with no reply yet, resent on the next launch.
pub mod pending_settings_store;
/// A file replaced whole, for the Android stores.
#[cfg(any(target_os = "android", test))]
mod replace_file;
/// User session and authentication state management.
pub mod session;
/// Turns off iOS's shake-to-undo prompt.
pub mod shake_to_edit;
/// Local theme cache so pre-auth screens render in the last-used theme.
pub mod theme_store;
/// Waiting the same way on every target: tokio natively, the browser's timers on the web.
pub mod timer;
