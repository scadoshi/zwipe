//! Outreach: the occasional personal emails Scotty sends about Zwipe, and the opt-out that stops
//! them.
//!
//! Account email (verification, password reset, change notices) is the auth domain's and ignores
//! the opt-out. Outreach email goes only to accounts that have not opted out, carries a signed
//! unsubscribe link and the one-click `List-Unsubscribe` headers, and is claimed per campaign and
//! account before it sends, so no account gets the same campaign twice.

pub mod models;
pub mod ports;
pub mod services;
