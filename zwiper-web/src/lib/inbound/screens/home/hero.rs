//! Activity's header of the user's own counters, which fetches them itself.

use chrono::Utc;
use components::{Panel, StatsStrip, StatsStripGhost};
use dioxus::prelude::*;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::http::contracts::metrics::HttpLifetimeCounters;
use zwipe_ui::home::{Figures, Scope};

use crate::inbound::caches::CachedMyCounts;
use crate::inbound::chrome::authed::use_authed;
use crate::inbound::screens::auth::hero::strip_figures;

/// The signed-in user's counters from the root's copy, fetched quietly while
/// `scope` is `Only me` and the copy is missing, another user's or a minute
/// old, and whether the last fetch failed. Another user's copy is never
/// returned.
pub fn use_my_counts(scope: Signal<Scope>) -> (Option<HttpLifetimeCounters>, bool) {
    let session: Signal<Option<Session>> = use_context();
    let mut cache: Signal<Option<CachedMyCounts>> = use_context();
    let mut failed = use_signal(|| false);
    let authed = use_authed();
    let user_id = session.peek().as_ref().map(|s| s.user.id);
    use_effect(move || {
        if scope() != Scope::OnlyMe {
            return;
        }
        let Some(user_id) = user_id else {
            return;
        };
        let fresh = cache
            .peek()
            .as_ref()
            .is_some_and(|c| c.is_fresh_for(user_id, Utc::now()));
        if fresh {
            return;
        }
        spawn(async move {
            if let Some(metrics) = authed
                .run_quiet("my_metrics", |c, s| async move { c.my_metrics(&s).await })
                .await
            {
                cache.set(Some(CachedMyCounts {
                    user_id,
                    metrics,
                    fetched_at: Utc::now(),
                }));
                failed.set(false);
            } else {
                failed.set(true);
            }
        });
    });
    let mine = cache
        .read()
        .as_ref()
        .filter(|c| Some(c.user_id) == user_id)
        .map(|c| c.metrics.clone());
    (mine, failed())
}

/// Activity's header: the user's own counters in Home's strip without the
/// mark, tagged `Live` once shown and `Only me`. The strip is a ghost until
/// `ready`, so the figures land with the rest of the screen; they are fetched
/// meanwhile all the same.
#[component]
pub fn MyCountsPanel(ready: bool) -> Element {
    let scope = use_signal(|| Scope::OnlyMe);
    let (mine, failed) = use_my_counts(scope);
    let shown = mine.as_ref().filter(|_| ready);
    let live = shown.is_some();
    // Counts that could not be fetched settle on zeros with the rest of the screen, untagged.
    let figures = match shown {
        Some(metrics) => Some(Figures::from(metrics)),
        None if ready && failed => Some(Figures::ZERO),
        None => None,
    };
    rsx! {
        div { class: "home-hero activity-counts",
            Panel {
                if ready {
                    StatsStrip {
                        figures: strip_figures(figures),
                        compact: true,
                        source: rsx! {
                            if live {
                                span { class: "stat-chip", "Live" }
                            }
                            span { class: "stat-chip", "{Scope::OnlyMe.label()}" }
                        },
                    }
                } else {
                    StatsStripGhost {
                        labels: strip_figures(None).into_iter().map(|(_, label)| label).collect::<Vec<_>>(),
                        chips: vec!["Live", Scope::OnlyMe.label()],
                    }
                }
            }
        }
    }
}
