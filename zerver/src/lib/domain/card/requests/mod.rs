//! Card request types.
//!
//! This module contains all request/response types for card operations.
//! Entities and value objects live in the sibling [`models`](crate::domain::card::models) module.

/// The error every catalog list read shares.
pub mod catalog_read;
/// Card creation/upsert operations.
pub mod create_card;
/// Get single/multiple cards operations.
pub mod get_card;
/// Get card profile operation.
pub mod get_card_profile;
/// Get Scryfall data operations.
pub mod get_scryfall_data;
