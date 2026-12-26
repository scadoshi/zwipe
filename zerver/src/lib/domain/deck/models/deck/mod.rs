//! Deck entity and related operations: server-side error types only.
//!
//! Domain types (`Deck`, `DeckEntry`, `DeckProfile`, etc.) live in zwipe-core.

/// The Activity screen's data.
pub mod activity;
/// Clear deck suppressions operation.
pub mod clear_deck_suppressions;
/// Clone deck operation.
pub mod clone_deck;
/// The commander deal: one page of the merged ranking over every commander a filter matches.
pub mod commander_deal;
/// Commander maybeboard operations (per-user "maybe this commander" list).
pub mod commander_maybeboard;
/// Suggested commanders and their dismissals.
pub mod commander_suggestions;
/// Create deck profile operation.
pub mod create_deck_profile;
/// Delete deck operation.
pub mod delete_deck;
/// Get complete deck operation (profile + cards).
pub mod get_deck;
/// Get single deck profile operation.
pub mod get_deck_profile;
/// Get tokens produced by all cards in a deck.
pub mod get_deck_tokens;
/// Home's own data: the week's outcomes, the card in the most decks and the card added last.
pub mod home;
/// Import a deck from Archidekt.
pub mod import_archidekt;
/// Activity grouped into the days of the viewer's own time zone.
pub mod local_days;
/// How a deck's own state moves card roles up or down in its swipe pile.
pub mod role_lifts;
/// Deck-aware card search (exclusion + synergy ordering).
pub mod search_deck_cards;
/// Deck share operations (share token create/revoke, public shared read).
pub mod share_deck;
/// Skip deck card operation (single durable suppression).
pub mod skip_deck_card;
/// Update deck profile operation.
pub mod update_deck_profile;
