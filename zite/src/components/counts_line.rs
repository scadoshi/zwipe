//! The three public counters on the home splash as one line of text, rounded as the app shows
//! them (31.8k, 264.4k).
//!
//! `metrics.json` is zerver's answer as of the last deploy, refreshed by the deploy workflow
//! before each build and baked into the prerender, so the page carries real numbers before any
//! script runs. After load the browser asks zerver once and swaps the answer in.

use std::sync::LazyLock;

use components::CountUp;
use dioxus::prelude::*;
use serde::Deserialize;
use zwipe_core::http::contracts::metrics::HttpPublicMetrics;

use crate::api;

/// What the deploy workflow writes: when it asked, and what zerver said.
#[derive(Deserialize)]
struct Baked {
    metrics: HttpPublicMetrics,
}

/// The last deploy's answer. `None` only if the file does not parse, and the figures then roll
/// until the live answer arrives.
static BAKED: LazyLock<Option<Baked>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../metrics.json")).ok());

/// The counters' line: each figure, then what it counts, side by side and wrapping as a whole
/// figure on a narrow screen.
#[component]
pub(crate) fn CountsLine() -> Element {
    // Only the browser asks; the prerender shows the baked copy.
    let live: Resource<Option<HttpPublicMetrics>> = use_resource(|| async {
        if !cfg!(target_arch = "wasm32") {
            return None;
        }
        api::client().fetch_public_metrics().await.ok()
    });

    let value = live.read();
    let figures = value
        .as_ref()
        .and_then(Option::as_ref)
        .or_else(|| BAKED.as_ref().map(|baked| &baked.metrics));
    let count =
        |pick: fn(&HttpPublicMetrics) -> i64| figures.map(|s| u64::try_from(pick(s)).unwrap_or(0));
    let line = [
        (count(|s| s.decks_created), "decks created"),
        (count(|s| s.searches), "searches run"),
        (count(|s| s.cards_swiped), "cards swiped"),
    ];

    rsx! {
        p { class: "home-counts-line",
            for (value , label) in line {
                span { key: "{label}", class: "home-count",
                    span { class: "home-count-num", CountUp { value, compact: true } }
                    " {label}"
                }
            }
        }
    }
}
