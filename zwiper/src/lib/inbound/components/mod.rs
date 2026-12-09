//! Reusable UI components.
//!
//! Provides Dioxus components used throughout the application for consistent UX.

/// Expandable accordion component.
pub mod accordion;
/// Authentication-related components (login form, register form).
pub mod auth;
/// A browse pile's swipe mode, which a set's page and the card search results open from a card.
pub mod browse_swipe;
/// The card filter: components' panel with the app's catalogs, toasts and hints.
pub mod card_filter;
/// The card search's lookup, signed in with a fresh session or signed out.
pub mod card_search;
/// The cards' stats the card details drawer shows.
pub mod card_stats_source;
/// App-wide cache of slow-changing filter catalogs (artists, sets, oracle tags…).
pub mod catalog_cache;
/// Generation counter that keeps a stale async reply from landing over a newer one.
pub mod generation;
/// One-time hint dialogs (per-account, tracked via `hints_shown`).
pub mod hint_dialog;
/// Home's call and suggested commanders, cached above the router.
pub mod home_call;
/// The deck list Home last drew, cached above the router.
pub mod home_decks;
/// The counters Home and Activity share, and Activity's header of the user's own.
pub mod home_hero;
/// Persistent, on-demand "?" help button (not one-time, no session dependency).
/// Interactive components (buttons, links, etc.).
pub mod interactions;
/// The app's lifecycle, fed by the native shell's window events.
pub mod lifecycle;
/// The melded cards behind meld halves, for the shared meld toggle.
pub mod meld_source;
/// Navigation plumbing (OS back-intent bridge).
pub mod navigation;
/// Runs a closure on each counter bump after mount.
pub mod on_bump;
/// Shared screen header (centered title + optional "?" hint trigger).
pub mod screen_header;
/// Send to: the sheet that adds a card to another deck.
pub mod send_to;
/// The account's settings fetched and applied, the theme by the latest choice.
pub mod settings_sync;
/// A swipe's confirmation: a chip, a toast or nothing, as the setting says.
pub mod swipe_confirm;
/// Usage telemetry buffer + flush loop.
pub mod telemetry;
/// Saving the theme to the account, shared by Settings and the main menu.
pub mod theme_save;
/// Raises zwipe-ui's toasts through the app's toaster.
pub mod ui_toast;
/// Blocking "Update required" screen (min-version gate).
pub mod update_required;
