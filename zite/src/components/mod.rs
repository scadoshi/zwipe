mod card_search;
mod featured_flavor;
mod open_app;
mod outcome;
mod page_meta;
mod stats_strip;
pub(crate) use card_search::NavCardSearch;
pub(crate) use featured_flavor::{FeaturedFlavor, dismiss_flavor_overlay};
pub(crate) use open_app::{OpenApp, OpenAppGhost};
pub(crate) use outcome::{Outcome, OutcomeGhost, OutcomeStage};
pub(crate) use page_meta::PageMeta;
pub(crate) use stats_strip::StatsStrip;

/// Browser `setTimeout` as a future. No-op off wasm (the server render never
/// runs the dismiss timers).
pub(crate) async fn sleep_ms(ms: u32) {
    #[cfg(target_arch = "wasm32")]
    gloo_timers::future::TimeoutFuture::new(ms).await;
    #[cfg(not(target_arch = "wasm32"))]
    let _ = ms;
}
