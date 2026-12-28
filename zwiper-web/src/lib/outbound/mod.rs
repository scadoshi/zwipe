//! The browser: its storage for the session, the theme and the counters,
//! its timer, leaving for another page and the clipboard.

pub mod browser;
pub mod cards_view_store;
pub mod counts_store;
pub mod deck_sort_store;
pub mod hand_places_store;
#[cfg(target_arch = "wasm32")]
pub mod leaving;
pub mod maybeboard_sort_store;
pub mod pending_logout;
pub mod scope_store;
pub mod session_store;
pub mod storage;
pub mod theme_store;
pub mod timer;
pub mod view_memory;
