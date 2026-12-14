mod card_search;
mod counts_line;
mod featured_flavor;
mod home_demo;
mod open_app;
mod outcome;
mod page_meta;
pub(crate) use card_search::NavCardSearch;
pub(crate) use counts_line::CountsLine;
pub(crate) use featured_flavor::{FeaturedFlavor, dismiss_flavor_overlay};
pub(crate) use home_demo::HomeDemo;
pub(crate) use open_app::{OpenApp, OpenAppGhost};
pub(crate) use outcome::{Outcome, OutcomeGhost, OutcomeStage};
pub(crate) use page_meta::PageMeta;

/// Browser `setTimeout` as a future. No-op off wasm (the server render never
/// runs the dismiss timers).
pub(crate) async fn sleep_ms(ms: u32) {
    #[cfg(target_arch = "wasm32")]
    gloo_timers::future::TimeoutFuture::new(ms).await;
    #[cfg(not(target_arch = "wasm32"))]
    let _ = ms;
}
