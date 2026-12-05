//! Card data handlers.

/// How a failed catalog read answers.
pub mod catalog_read;
pub mod featured_flavor;
pub mod get_artists;
pub mod get_card;
pub mod get_card_roles;
pub mod get_card_stats;
pub mod get_card_types;
pub mod get_keyword_reminders;
pub mod get_keywords;
pub mod get_languages;
pub mod get_named_cards;
pub mod get_oracle_tag_examples;
pub mod get_oracle_tags;
pub mod get_oracle_words;
pub mod get_printings;
pub mod get_set_catalog;
pub mod get_sets;
pub mod get_ub_franchises;
pub mod lookup_cards;
pub mod search_card;
pub mod search_commanders;
pub mod search_set_cards;

pub use featured_flavor::get_featured_flavor;
pub use get_artists::get_artists;
pub use get_card::get_card;
pub use get_card_roles::get_card_roles;
pub use get_card_stats::get_card_stats;
pub use get_card_types::get_card_types;
pub use get_keyword_reminders::get_keyword_reminders;
pub use get_keywords::get_keywords;
pub use get_languages::get_languages;
pub use get_named_cards::get_named_cards;
pub use get_oracle_tag_examples::get_oracle_tag_examples;
pub use get_oracle_tags::get_oracle_tags;
pub use get_oracle_words::get_oracle_words;
pub use get_printings::get_printings;
pub use get_set_catalog::get_set_catalog;
pub use get_sets::get_sets;
pub use get_ub_franchises::get_ub_franchises;
pub use lookup_cards::lookup_cards;
pub use search_card::search_cards;
pub use search_commanders::search_commanders;
pub use search_set_cards::search_set_cards;
