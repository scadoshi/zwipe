//! Card data API client operations.
//!
//! Methods for fetching MTG card data:
//! card search, individual card retrieval, and metadata lookups.

/// Fetch the featured flavor card (one shared pick per UTC hour).
pub mod featured_flavor;
/// Fetch all unique artist names.
pub mod fetch_artists;
/// Fetch a single card by ID.
pub mod fetch_card;
/// Fetch the card-role catalog (slug, display name, short name).
pub mod fetch_card_roles;
/// Fetch a card's public numbers by oracle ID.
pub mod fetch_card_stats;
/// Fetch all card types (creature, instant, etc.).
pub mod fetch_card_types;
/// Fetch the served keyword-reminder catalog.
pub mod fetch_keyword_reminders;
/// Fetch all keyword abilities.
pub mod fetch_keywords;
/// Fetch all available languages.
pub mod fetch_languages;
/// Fetch every card by its name's slug, with no account.
pub mod fetch_named_cards;
/// Fetch one page of an oracle tag's example cards, with no account.
pub mod fetch_oracle_tag_examples;
/// Fetch the oracle tag catalog.
pub mod fetch_oracle_tags;
/// Fetch all normalized oracle text words.
pub mod fetch_oracle_words;
/// Fetch all printings of a card by oracle ID.
pub mod fetch_printings;
/// Fetch all card sets.
pub mod fetch_set_catalog;
/// Fetch one set's most played card.
pub mod fetch_set_top_card;
pub mod fetch_sets;
/// Fetch the Universes Beyond franchise catalog.
pub mod fetch_ub_franchises;
/// Look cards up by name for the card search, signed in or out.
pub mod lookup_cards;
/// Search cards with filters.
pub mod search_cards;
/// Search commander candidates (popularity-ordered, banded, wildcarded).
pub mod search_commanders;
pub mod search_set_cards;
