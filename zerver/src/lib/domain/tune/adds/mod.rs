//! Adds: the cards a deck is missing, picked by a model from a list the code builds.
//!
//! [`prompt`] holds what the model is asked and the shape of its answer, [`roles`] tests a
//! counted role tag against the card's own words, and [`five`] checks what a reason claims and
//! chooses the picks a player sees.

pub mod candidates;
pub mod five;
pub mod prompt;
pub mod roles;
