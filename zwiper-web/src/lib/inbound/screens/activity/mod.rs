//! Activity: how the user picks, read from their swipes. The year's
//! heatmap, what their swipes came to, their rates by card role and oracle
//! tag, and the cards they keep passing on. Reached from Home's counters.
//!
//! The counts head the page with Totals under them. Card roles sits beside
//! Oracle tags, then Most skipped and the year each span the page, the year
//! last so the heatmap reads at size. Every section is a plain heading over a
//! body that is always shown.

pub mod sections;

use components::deck_cursor::use_card_list_cursor;
use components::{
    ActivityPassesGhost, ActivityRatesGhost, ActivityTotalsGhost, ActivityYearGhost,
    HoverStackHost, MyCounts, ScreenLoadFailed, use_hover_stack, use_kept, use_kept_scroll,
};
use dioxus::prelude::*;
use uuid::Uuid;
use zwipe_core::http::contracts::suggestions::HttpActivity;
use zwipe_ui::activity::has_anything;
use zwipe_ui::home::{Figures, Scope};
use zwipe_ui::screens::activity::{LOAD_FAILED, Section, shows_counts};
use zwipe_ui::shortcuts::ListLayout;
use zwipe_ui::telemetry::vocabulary::Screen;

use self::sections::{ActivityRates, ActivityTotals, ActivityYear, HardPassesPanel};
use crate::inbound::cards::card_row::{CardOverlaysHost, ShowRowArt, use_card_overlays};
use crate::inbound::cards::otag::{OtagExamplesHost, use_otag_reveals};
use crate::inbound::cards::row_keys::use_card_row_keys;
use crate::inbound::cards::stack_view::use_row_faces;
use crate::inbound::chrome::authed::use_authed;
use crate::inbound::chrome::one_time_hint::{OneTimeHint, OneTimeHintDialog, use_one_time_hint};
use crate::inbound::screens::auth::hero::strip_figures;
use crate::inbound::screens::home::hero::use_my_counts;
use crate::inbound::shell::ScreenFrame;
use crate::inbound::telemetry;

/// What the screen scrolls with, so Back to it finds it where it was.
const ACTIVITY_SCROLLERS: [&str; 1] = [".web-activity"];

/// Activity while it loads, in the loaded screen's layout: Totals, Card
/// roles beside Oracle tags, then Most skipped and the year at the page's
/// width, every section open.
#[component]
fn ActivitySkeleton() -> Element {
    rsx! {
        ActivityTotalsGhost {}
        div { class: "web-columns",
            for section in [Section::Roles, Section::Tags] {
                div { key: "{section.title()}", class: "web-column",
                    ActivityRatesGhost { section }
                }
            }
        }
        ActivityPassesGhost {}
        ActivityYearGhost {}
    }
}

/// Activity. The fetch runs once per visit with the skeleton up; a failure
/// says so on the page with Retry, which fetches again under the skeleton, the
/// counts too where they failed as well,
/// and an account with nothing swiped gets one line.
#[component]
pub fn Activity() -> Element {
    telemetry::use_telemetry_screen(Screen::Activity);
    let authed = use_authed();
    let hint_open = use_one_time_hint(OneTimeHint::Activity);
    let mut hint_again = hint_open;
    let show_row_art = use_signal(|| true);
    use_context_provider(|| ShowRowArt(show_row_art));
    let examples = use_otag_reveals("activity");
    let overlays = use_card_overlays();
    let hover_stack = use_hover_stack();
    let expanded_card: Signal<Option<Uuid>> = use_kept("expanded card", || None);
    use_row_faces();

    let mut activity: Signal<Option<HttpActivity>> = use_signal(|| None);
    let mut is_loading = use_signal(|| true);
    let mut load_failed = use_signal(|| false);
    let load = use_callback(move |()| {
        is_loading.set(true);
        load_failed.set(false);
        spawn(async move {
            // Quiet: the page says it failed, with Retry, so a toast would only repeat it.
            match authed
                .try_run_quiet("load_activity", |c, s| async move { c.activity(&s).await })
                .await
            {
                Ok(mut found) => {
                    zwipe_ui::activity::order_passes(&mut found);
                    activity.set(Some(found));
                }
                Err(_) => load_failed.set(true),
            }
            is_loading.set(false);
        });
    });
    use_hook(move || load.call(()));
    let listed = use_memo(move || activity.read().is_some());
    use_kept_scroll("activity scroll", &ACTIVITY_SCROLLERS, listed.into());
    let (counts, retry_counts) = use_my_counts(use_signal(|| Scope::OnlyMe));
    // The page's one Retry fetches everything that failed.
    let retry = move |()| {
        load.call(());
        if let Some(retry_counts) = retry_counts {
            retry_counts.call(());
        }
    };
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
            rows_in: activity.read().is_some(),
            on_hint: move |()| hint_again.set(true),
            div {
                class: "screen-content",
                div { class: "flex-col web-activity web-page",
                    if shows_counts(load_failed(), counts.is_some()) {
                        div { class: "web-hero",
                            MyCounts {
                                live: counts.is_some(),
                                figures: strip_figures(counts.as_ref().map(Figures::from)),
                                ready: !is_loading(),
                                on_retry: retry_counts,
                            }
                        }
                    }
                    if is_loading() {
                        ActivitySkeleton {}
                    } else if load_failed() {
                        ScreenLoadFailed { message: LOAD_FAILED, on_retry: retry }
                    } else if let Some(found) = activity().filter(has_anything) {
                        ActivityTotals { outcomes: found.outcomes }
                        ActivityRates { activity: found.clone() }
                        HardPassesPanel { passes: found.passes.clone(), expanded_card }
                        ActivityYear { activity: found }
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
