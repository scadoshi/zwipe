//! Playstyle: what the user builds, read from every deck they own, and their
//! staples. The suggested commanders live on the Commanders screen.
//!
//! Every profile section is a fold under the deck page's group head. A wide
//! window opens them all on arrival, a narrow one only Colors. On a wide window the profile's Summary is the hero at the
//! top of zite's page, with Staples beside the folds; below the breakpoint
//! it is one column. Staples' chip rows sit above its panel at every width.

mod profile;
mod rows;
mod skeleton;
mod suggestions;

use std::collections::HashSet;

use components::deck_cursor::use_card_list_cursor;
use components::{HoverStackHost, use_hover_stack};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::http::contracts::suggestions::HttpStaple;
use zwipe_ui::playstyle::StapleDeck;
use zwipe_ui::screens::playstyle::Section;
use zwipe_ui::shortcuts::ListLayout;
use zwipe_ui::telemetry::vocabulary::Screen;

use self::profile::{BuilderProfileSections, ProfileSummary};
use self::rows::StaplesPanel;
pub use self::rows::SuggestionReasons;
use self::skeleton::PlaystyleSkeleton;
pub(crate) use self::suggestions::{
    Held, SuggestedFold, SuggestedOverlays, Suggestions, use_deck_profiles, use_held,
    use_suggestions,
};
use crate::inbound::cards::card_row::{CardOverlaysHost, ShowRowArt, use_card_overlays};
use crate::inbound::cards::otag::{OtagExamplesHost, use_otag_reveals};
use crate::inbound::cards::row_keys::use_card_row_keys;
use crate::inbound::cards::stack_view::use_row_faces;
use crate::inbound::chrome::media::use_wide;
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;

/// The Playstyle screen.
#[component]
pub fn Playstyle() -> Element {
    telemetry::use_telemetry_screen(Screen::SuggestedCommanders);
    let hint_open = use_one_time_hint(OneTimeHint::SuggestedCommanders);
    let show_row_art = use_signal(|| true);
    use_context_provider(|| ShowRowArt(show_row_art));
    let examples = use_otag_reveals("playstyle");
    let overlays = use_card_overlays();
    let hover_stack = use_hover_stack();

    let expanded_card: Signal<Option<Uuid>> = use_signal(|| None);
    let Held {
        deck_count,
        profile,
        is_loading,
        load_failed,
        ..
    } = use_held();
    let deck_profiles = use_deck_profiles();
    // The titles of the profile folds shut. A wide window opens them all on arrival; a narrow one
    // only Colors, as the app does. The window's first report can land after a held profile
    // draws, so the arrival follows it.
    let wide = use_wide();
    let mut folded: Signal<HashSet<String>> = use_signal(HashSet::new);
    use_effect(move || {
        if is_loading() {
            return;
        }
        folded.set(if wide() {
            HashSet::new()
        } else {
            Section::ALL
                .into_iter()
                .filter(|s| !s.opens_on_entry())
                .map(|s| s.title().to_owned())
                .collect()
        });
    });
    use_row_faces();
    // Every card the screen lists, which the card keys act on.
    let listed_cards = use_memo(move || {
        profile
            .read()
            .as_ref()
            .map_or_default(|p| p.staples.iter().map(|s| s.card.clone()).collect::<Vec<_>>())
    });
    use_card_row_keys(listed_cards, expanded_card, ListLayout::One);
    // The arrow keys and j and k move a cursor through the Staples rows.
    use_card_list_cursor();

    let cold_start = deck_count() == 0;
    // The user's decks, which name a staple's deck chips; none until they load.
    let staple_decks: Vec<StapleDeck> = deck_profiles
        .read()
        .as_ref()
        .map_or_default(|decks| decks.iter().map(StapleDeck::from).collect());
    let staples: Vec<HttpStaple> = profile
        .read()
        .as_ref()
        .map_or_default(|p| p.staples.clone());

    rsx! {
        ScreenFrame {
            title: "Playstyle",
            on_hint: move |()| {
                let mut hint_open = hint_open;
                hint_open.set(true);
            },
            div {
                class: "screen-content",
                onmousemove: move |e| hover_stack.track(e.client_coordinates().x),
                if is_loading() {
                    PlaystyleSkeleton { wide: wide() }
                } else if load_failed() {
                    div { class: "message-empty",
                        span { class: "chip-note", "Couldn't load your playstyle" }
                    }
                } else if cold_start {
                    div { class: "message-empty",
                        span { class: "chip-note", "Build a deck to see your playstyle" }
                    }
                } else {
                    // The lists settle into place when a Show, Type or Color chip filters them.
                    div { class: "web-playstyle web-playstyle-grid web-page content-enter", "data-settle-scope": "",
                        if let Some(profile) = profile() {
                            div { class: "web-hero web-playstyle-summary-hero web-playstyle-cell",
                                ProfileSummary { profile, folded }
                            }
                        }
                        div { class: "web-columns",
                            if let Some(profile) = profile() {
                                div { class: "web-playstyle-profile",
                                    BuilderProfileSections { profile, folded }
                                }
                            }
                            if !staples.is_empty() {
                                div { class: "web-playstyle-list",
                                    StaplesPanel { staples, deck_count: deck_count(), decks: staple_decks, expanded_card }
                                }
                            }
                        }
                    }
                }
            }
        }
        OneTimeHintDialog { hint: OneTimeHint::SuggestedCommanders, open: hint_open }
        HoverStackHost { stack: hover_stack }
        CardOverlaysHost { overlays }
        OtagExamplesHost { examples }
    }
}
