mod app_failed;
pub(crate) mod browse_swipe;
pub(crate) mod card_grid;
mod card_search;
pub(crate) mod card_sources;
mod counts_line;
mod home_demo;
mod image_preview;
mod open_app;
mod oracle_tags;
mod outcome;
mod page_meta;
mod screen_style;
pub(crate) use app_failed::{AppFailed, PAGE_LOAD_FAILED};
pub(crate) use card_search::NavCardSearch;
pub(crate) use counts_line::CountsLine;
pub(crate) use home_demo::{HomeDemo, use_demo_keep};
pub(crate) use image_preview::ImagePreview;
pub(crate) use open_app::{OpenApp, OpenAppGhost};
pub(crate) use oracle_tags::{Examples, use_describe_tag, use_tag_browser};
pub(crate) use outcome::{Outcome, OutcomeGhost, OutcomeStage};
pub(crate) use page_meta::PageMeta;
pub(crate) use screen_style::{DeckPageStyle, DemoExamplesStyle, HeaderTitleStyle, ScreenStyle};

/// Browser `setTimeout` as a future. No-op off wasm (the server render never
/// runs the dismiss timers).
pub(crate) async fn sleep_ms(ms: u32) {
    #[cfg(target_arch = "wasm32")]
    gloo_timers::future::TimeoutFuture::new(ms).await;
    #[cfg(not(target_arch = "wasm32"))]
    let _ = ms;
}
