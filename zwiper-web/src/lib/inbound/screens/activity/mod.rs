//! Activity: how the user picks, read from their swipes. The year's
//! heatmap, what their swipes came to, their rates by card role and oracle
//! tag, and the cards they keep passing on. Reached from Home's counters.
//!
//! The counts are the hero at the top, the Activity section spans the page
//! under them so the year's heatmap reads at size, and under it Most skipped
//! takes the left column, Card roles and Oracle tags the right. Each section
//! sits under the deck page's group head. A wide window opens them all on
//! arrival; a narrow one opens only Activity, as the app does.

pub mod sections;

use components::deck_cursor::use_card_list_cursor;
use components::{
    ActivityRatesGhost, ActivityYearGhost, CardListFoldGhost, HoverStackHost, use_hover_stack,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::http::contracts::suggestions::HttpActivity;
use zwipe_ui::activity::has_anything;
use zwipe_ui::screens::activity::{PASSES_TITLE, Section};
use zwipe_ui::shortcuts::ListLayout;
use zwipe_ui::telemetry::vocabulary::Screen;

use self::sections::{ActivityRates, ActivityYear, HardPassesPanel};
use crate::inbound::cards::card_row::{CardOverlaysHost, ShowRowArt, use_card_overlays};
use crate::inbound::cards::otag::{OtagExamplesHost, use_otag_reveals};
use crate::inbound::cards::row_keys::use_card_row_keys;
use crate::inbound::cards::stack_view::use_row_faces;
use crate::inbound::chrome::authed::use_authed;
use crate::inbound::chrome::media::use_wide;
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
use crate::inbound::screens::home::hero::MyCountsPanel;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;

/// Activity while it loads, in the loaded screen's layout: the Activity
/// section at the page's width, then Most skipped beside Card roles and
/// Oracle tags, those two shut on arrival unless the window is `wide`.
#[component]
fn ActivitySkeleton(wide: bool) -> Element {
    telemetry::use_telemetry_screen(Screen::Activity);
    rsx! {
        div { class: "web-activity-year", ActivityYearGhost {} }
        div { class: "web-columns",
            div { class: "web-column",
                CardListFoldGhost { chars: PASSES_TITLE.len(), hint: true, rows: 10, class: "activity-passes" }
            }
            div { class: "web-column",
                div { class: "web-activity-rates",
                    for section in [Section::Roles, Section::Tags] {
                        ActivityRatesGhost { key: "{section.title()}", section, shut: !wide && !section.opens_on_entry() }
                    }
                }
            }
        }
    }
}

/// Activity. The fetch runs once per visit with the skeleton up; a failure
/// toasts and says so, and an account with nothing swiped gets one line.
#[component]
pub fn Activity() -> Element {
    let authed = use_authed();
    let wide = use_wide();
    let hint_open = use_one_time_hint(OneTimeHint::Activity);
    let mut hint_again = hint_open;
    let show_row_art = use_signal(|| true);
    use_context_provider(|| ShowRowArt(show_row_art));
    let examples = use_otag_reveals("activity");
    let overlays = use_card_overlays();
    let hover_stack = use_hover_stack();
    let expanded_card: Signal<Option<Uuid>> = use_signal(|| None);
    use_row_faces();

    let mut activity: Signal<Option<HttpActivity>> = use_signal(|| None);
    let mut is_loading = use_signal(|| true);
    let mut load_failed = use_signal(|| false);
    use_hook(move || {
        spawn(async move {
            match authed
                .try_run("load_activity", |c, s| async move { c.activity(&s).await })
                .await
            {
                Ok(found) => activity.set(Some(found)),
                Err(_) => load_failed.set(true),
            }
            is_loading.set(false);
        });
    });
    // Most skipped's cards, which the card keys act on.
    let pass_cards = use_memo(move || {
        activity.read().as_ref().map_or_default(|found| {
            found
                .passes
                .iter()
                .map(|p| p.card.clone())
                .collect::<Vec<_>>()
        })
    });
    use_card_row_keys(pass_cards, expanded_card, ListLayout::One);
    // The arrow keys and h, j, k and l move a cursor through the rows.
    use_card_list_cursor();

    rsx! {
        ScreenFrame {
            title: "Activity",
            on_hint: move |()| hint_again.set(true),
            div {
                class: "screen-content",
                onmousemove: move |e| hover_stack.track(e.client_coordinates().x),
                div { class: "flex-col web-activity web-page",
                    div { class: "web-hero",
                        MyCountsPanel { ready: !is_loading() }
                    }
                    if is_loading() {
                        ActivitySkeleton { wide: wide() }
                    } else if load_failed() {
                        div { class: "message-empty",
                            span { class: "chip-note", "Couldn't load your activity" }
                        }
                    } else if let Some(found) = activity().filter(has_anything) {
                        ActivityYear { activity: found.clone() }
                        div { class: "web-columns",
                            div { class: "web-column",
                                HardPassesPanel { passes: found.passes.clone(), expanded_card }
                            }
                            div { class: "web-column",
                                ActivityRates { activity: found, wide: wide() }
                            }
                        }
                    } else {
                        div { class: "message-empty",
                            span { class: "chip-note", "Swipe some cards to see your activity" }
                        }
                    }
                }
            }
        }
        OneTimeHintDialog { hint: OneTimeHint::Activity, open: hint_open }
        OtagExamplesHost { examples }
        HoverStackHost { stack: hover_stack }
        CardOverlaysHost { overlays }
    }
}
