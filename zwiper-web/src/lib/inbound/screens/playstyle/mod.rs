//! Playstyle: what the user builds, read from every deck they own, and their
//! staples. The suggested commanders live on the Commanders screen.
//!
//! Every section is a plain heading over a body that is always shown. The
//! profile's Summary is first at every width, its figures on one line. On a
//! wide window it is the hero at the top of zite's page, with Staples after
//! the profile; below the breakpoint the page is one column.
//! Staples' chip rows sit above its panel at every width.

mod profile;
mod rows;
mod skeleton;
mod suggestions;

use components::deck_cursor::use_card_list_cursor;
use components::{HoverStackHost, ScreenLoadFailed, use_hover_stack, use_kept, use_kept_scroll};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::http::contracts::suggestions::HttpStaple;
use zwipe_ui::playstyle::StapleDeck;
use zwipe_ui::screens::home::PLAY_STYLE_FAILED;
use zwipe_ui::shortcuts::ListLayout;
use zwipe_ui::telemetry::vocabulary::Screen;

use self::profile::{BuilderProfileSections, ProfileSummary};
use self::rows::StaplesPanel;
use self::skeleton::PlaystyleSkeleton;
pub(crate) use self::suggestions::{
    Held, SuggestedOverlays, SuggestedSection, Suggestions, use_deck_profiles,
    use_deck_profiles_load, use_held, use_suggestions,
};
use crate::inbound::cards::card_row::{CardOverlaysHost, ShowRowArt, use_card_overlays};
use crate::inbound::cards::otag::{OtagExamplesHost, use_otag_reveals};
use crate::inbound::cards::row_keys::use_card_row_keys;
use crate::inbound::cards::stack_view::use_row_faces;
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
use crate::inbound::router::Route;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;

/// What the screen scrolls with, so Back to it finds it where it was.
const PLAYSTYLE_SCROLLERS: [&str; 1] = [".web-playstyle"];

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

    let expanded_card: Signal<Option<Uuid>> = use_kept("expanded card", || None);
    let held = use_held();
    let Held {
        deck_count,
        profile,
        is_loading,
        load_failed,
        ..
    } = held;
    let (deck_profiles, load_deck_profiles) = use_deck_profiles_load();
    let listed = use_memo(move || !is_loading());
    use_kept_scroll("playstyle scroll", &PLAYSTYLE_SCROLLERS, listed.into());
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

    // The decks fail quietly, so Retry asks for them again too when they are missing.
    let retry = move |()| {
        held.refetch();
        if deck_profiles.peek().is_none() {
            load_deck_profiles.call(());
        }
    };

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
                if is_loading() {
                    PlaystyleSkeleton {}
                } else if load_failed() {
                    ScreenLoadFailed { message: PLAY_STYLE_FAILED, on_retry: retry }
                } else if cold_start {
                    components::PlaystyleEmpty {
                        on_create: move |()| {
                            navigator().push(Route::CreateDeck {});
                        },
                    }
                } else {
                    // The lists settle into place when a Show, Type or Color chip filters them.
                    div { class: "web-playstyle web-playstyle-grid web-page content-enter", "data-settle-scope": "",
                        if let Some(profile) = profile() {
                            div { class: "web-hero web-playstyle-summary-hero web-playstyle-cell",
                                ProfileSummary { profile }
                            }
                        }
                        div { class: "web-columns",
                            if let Some(profile) = profile() {
                                div { class: "web-playstyle-profile",
                                    BuilderProfileSections { profile }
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
