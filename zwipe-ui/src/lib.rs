//! The screen logic every Zwipe client shares: zwiper (the app) and
//! zwiper-web.
//!
//! Each client draws its screens its own way. What a screen shows and does
//! is decided here once, as pure functions and plain types, so the clients
//! can't drift apart. Nothing here names a UI crate, so it builds for
//! iOS, Android and the browser alike. Domain rules the server
//! shares live in zwipe-core instead.
#![warn(clippy::must_use_candidate)]

pub mod account;
pub mod activity;
pub mod add;
pub mod buy;
pub mod card;
pub mod changelog;
pub mod check_email;
pub mod colors;
pub mod commander;
pub mod confirm;
pub mod confirm_hold;
pub mod deck;
pub mod deck_cards;
pub mod deck_signals;
pub mod dictionary;
pub mod die;
pub mod filter;
pub mod generation;
pub mod guides;
pub mod hint;
pub mod home;
pub mod pending_settings;
pub mod playstyle;
pub mod screens;
pub mod send_to;
pub mod session;
pub mod settings;
pub mod shortcuts;
pub mod stack;
pub mod stores;
pub mod support;
pub mod telemetry;
pub mod text;
pub mod theme_sync;
pub mod timing;
pub mod toast;
pub mod tone;
pub mod write_id;
pub mod write_repeat;

#[cfg(test)]
mod test_support;
