//! A chart's open row can come back from Back behind its See more fold, so the fold opens for it.

use components::{Bar, BarChart, BarOrientation};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;

/// Seven tappable rows, two past the fold.
fn bars() -> Vec<Bar> {
    [
        (7, 100),
        (6, 90),
        (5, 80),
        (4, 70),
        (3, 60),
        (2, 50),
        (1, 40),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (count, pct))| Bar::new(format!("role-{i}"), count, pct))
    .collect()
}

/// A folded chart of [`bars`] with `selected` open, rendered after its effects run.
fn chart(selected: Option<&'static str>) -> String {
    let mut dom = VirtualDom::new_with_props(
        |selected: Option<&'static str>| {
            rsx! {
                BarChart {
                    bars: bars(),
                    orientation: BarOrientation::Horizontal,
                    on_bar: Callback::new(|_: String| {}),
                    selected: selected.map(str::to_owned),
                    reveal: Callback::new(|key: String| rsx! {
                        span { "Tags for {key}" }
                    }),
                    fold: true,
                }
            }
        },
        selected,
    );
    dom.rebuild_in_place();
    dom.render_immediate(&mut NoOpMutations);
    dioxus_ssr::render(&dom)
}

#[test]
fn a_selection_behind_the_fold_opens_it() {
    assert!(chart(Some("role-6")).contains("chart-fold open"));
}

#[test]
fn the_fold_stays_shut_for_a_selection_above_it_or_none() {
    assert!(!chart(Some("role-1")).contains("chart-fold open"));
    assert!(!chart(None).contains("chart-fold open"));
}
