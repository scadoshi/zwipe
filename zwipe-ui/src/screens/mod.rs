//! Screen models: one per screen, holding what the screen knows, what a user can do on it and what each action asks the client to do.
//!
//! Each model is a `State` the client keeps for one visit, an `Action` for every tap, key or reply, and the `Effect`s [`deck_list::State::update`] and its siblings return. The model never fetches, spawns or navigates; the client performs each effect and feeds replies back in as actions.

pub mod about;
pub mod account;
pub mod activity;
pub mod add_cards;
pub mod card_lookup;
pub mod card_results;
pub mod card_search;
pub mod commander_maybeboard;
pub mod config;
pub mod deck_cards;
pub mod deck_export;
pub mod deck_form;
pub mod deck_import;
pub mod deck_list;
pub mod deck_view;
pub mod forgot_password;
pub mod home;
pub mod login;
pub mod oracle_tag_dictionary;
pub mod oracle_tag_examples;
pub mod playstyle;
pub mod printing_sheet;
pub mod register;
pub mod remove_cards;
pub mod set_cards;
pub mod set_list;
pub mod suggested_commanders;
pub mod swipe_select;
pub mod tune_adds;
pub mod tune_cuts;
pub mod tune_run;
