//! Tune: what a model says about a deck, checked before a player sees it.
//!
//! One feature so far, Cuts: the cards a deck would miss least. The deck goes to the model as a
//! brief ([`brief`]), the prompt and its answer shape live in [`prompt`], and [`checks`] keeps
//! only the cuts that hold up against the deck. Each run is stored, which is what serves a saved
//! answer, the daily run count, the monthly spend cap and the record of what players did with
//! each cut.

pub mod abilities;
pub mod adds;
pub mod aim;
pub mod breaker;
pub mod brief;
pub mod checks;
pub mod cost_note;
pub mod factcheck;
pub mod flags;
pub mod groups;
pub mod meter;
pub mod models;
pub mod notes;
pub mod pace;
pub mod ports;
pub mod pricing;
pub mod prompt;
pub mod reminders;
pub mod services;
pub mod shortlist;
pub mod stream;
mod text;
pub mod text_facts;
