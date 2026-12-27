//! Activity's header of the user's own counters, which fetches them itself.

use chrono::Utc;
use components::MyCounts;
use dioxus::prelude::*;
use zwipe_core::domain::auth::models::session::Session;
use zwipe_core::http::contracts::metrics::HttpLifetimeCounters;
use zwipe_ui::home::{Figures, Scope};

use crate::inbound::caches::CachedMyCounts;
use crate::inbound::chrome::authed::use_authed;
use crate::inbound::screens::auth::hero::strip_figures;

/// The signed-in user's counters from the root's copy, fetched quietly while
/// `scope` is `Only me` and the copy is missing, another user's or a minute
/// old, and once a fetch failed with no copy to show, what fetches them again.
/// Another user's copy is never returned.
pub fn use_my_counts(scope: Signal<Scope>) -> (Option<HttpLifetimeCounters>, Option<Callback<()>>) {
    let session: Signal<Option<Session>> = use_context();
    let mut cache: Signal<Option<CachedMyCounts>> = use_context();
    let mut failed = use_signal(|| false);
    let authed = use_authed();
    let user_id = session.peek().as_ref().map(|s| s.user.id);
    let fetch = use_callback(move |(): ()| {
        let Some(user_id) = user_id else {
            return;
        };
        failed.set(false);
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
            } else {
                failed.set(true);
            }
        });
    });
    use_effect(move || {
        if scope() != Scope::OnlyMe {
            return;
        }
        let fresh = cache
            .peek()
            .as_ref()
            .is_some_and(|c| user_id.is_some_and(|user_id| c.is_fresh_for(user_id, Utc::now())));
        if !fresh {
            fetch.call(());
        }
    });
    let mine = cache
        .read()
        .as_ref()
        .filter(|c| Some(c.user_id) == user_id)
        .map(|c| c.metrics.clone());
    let retry = (failed() && mine.is_none()).then_some(fetch);
    (mine, retry)
}

/// Activity's header, [`MyCounts`], over the user's own counters. They are fetched while it waits
/// for `ready` all the same.
#[component]
pub fn MyCountsPanel(ready: bool) -> Element {
    let scope = use_signal(|| Scope::OnlyMe);
    let (mine, on_retry) = use_my_counts(scope);
    rsx! {
        MyCounts {
            live: mine.is_some(),
            figures: strip_figures(mine.as_ref().map(Figures::from)),
            ready,
            on_retry,
        }
    }
}
