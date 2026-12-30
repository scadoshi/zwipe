//! Adds: the cards a deck is missing, picked by a model from a list the code builds.
//!
//! [`colors`] says which colors a deck's adds stay inside, [`candidates`] builds that list, [`facts`] writes the lines the model reads above each
//! candidate, [`prompt`] holds what the model is asked and the shape of its answer, [`roles`]
//! tests a counted role tag against the card's own words, [`checks`] drops the picks that
//! don't hold up, and [`five`] checks what a reason claims and chooses the picks a player
//! sees.

pub mod candidates;
pub mod checks;
pub mod colors;
pub mod facts;
pub mod five;
pub mod prompt;
pub mod roles;
