//! A role that comes to a deck grows its row into Card roles and one that goes shrinks out, so
//! the Oracle tags under them slide instead of jumping a row at once.

#![expect(
    clippy::unwrap_used,
    reason = "a test: a time past the clock's end or a role with no row fails it"
)]

use std::time::Duration;

use components::{MAGIC_CSS, RoleOdds};
use dioxus::dioxus_core::NoOpMutations;
use dioxus::prelude::*;
use tokio::time;
use zwipe_core::domain::card::card_role;
use zwipe_core::domain::deck::deck_metrics::DeckMetrics;

/// The deck's roles and their counts, the largest first.
static ROLES: GlobalSignal<Vec<(&'static str, usize)>> =
    Signal::global(|| vec![("ramp", 4), ("draw", 2)]);

fn chart() -> Element {
    let metrics = DeckMetrics {
        land_count: 36,
        nonland_count: 20,
        card_role_counts: ROLES(),
        ..DeckMetrics::from_entries(&[])
    };
    rsx! {
        RoleOdds { metrics }
    }
}

/// Gives the deck `roles` and draws for `ms` milliseconds.
async fn deal(dom: &mut VirtualDom, roles: &[(&'static str, usize)], ms: u64) {
    dom.in_runtime(|| *ROLES.write() = roles.to_vec());
    run(dom, ms).await;
}

/// Runs the chart's timers for `ms` milliseconds, drawing as they fire.
async fn run(dom: &mut VirtualDom, ms: u64) {
    let end = time::Instant::now()
        .checked_add(Duration::from_millis(ms))
        .unwrap();
    while time::timeout_at(end, dom.wait_for_work()).await.is_ok() {
        dom.render_immediate(&mut NoOpMutations);
    }
}

/// The attributes of `role`'s entry after its class, or `None` with no row for it.
fn entry(dom: &VirtualDom, role: &str) -> Option<String> {
    let label = format!(">{}<", card_role::label_for_short_name(role));
    let html = dioxus_ssr::render(dom);
    html.split(r#"<div class="entry-ease""#)
        .skip(1)
        .find(|row| row.contains(&label))
        .and_then(|row| row.split_once('>'))
        .map(|(attributes, _)| attributes.to_owned())
}

#[tokio::test]
async fn a_new_role_grows_in_and_a_gone_one_shrinks_out() {
    let mut dom = VirtualDom::new(chart);
    dom.rebuild_in_place();
    assert_eq!(entry(&dom, "ramp").unwrap(), "", "there from the start");
    assert!(dioxus_ssr::render(&dom).contains("chart-bar"));

    deal(&mut dom, &[("ramp", 4), ("draw", 2), ("remov", 1)], 50).await;
    assert!(entry(&dom, "remov").unwrap().contains("data-entering"));
    assert_eq!(
        entry(&dom, "draw").unwrap(),
        "",
        "the rest stay as they are"
    );

    deal(&mut dom, &[("remov", 5), ("ramp", 4), ("draw", 2)], 50).await;
    assert_eq!(
        entry(&dom, "remov").unwrap(),
        "",
        "a row that changes places doesn't grow in again"
    );
    assert!(
        !dioxus_ssr::render(&dom).contains("chart-bar"),
        "nor does its bar"
    );

    deal(&mut dom, &[("ramp", 4), ("draw", 2)], 50).await;
    assert!(entry(&dom, "remov").unwrap().contains("data-leaving"));
    run(&mut dom, 400).await;
    assert_eq!(entry(&dom, "remov"), None, "dropped once it has shrunk");
    assert_eq!(entry(&dom, "ramp").unwrap(), "");
}

#[test]
fn a_row_that_eases_keeps_its_chart_s_columns_and_its_chip_s_shadow() {
    for rule in [
        ".chart-rows .entry-ease,\n.chart-rows .entry-ease-inner {\n    grid-column: 1 / -1;\n    grid-template-columns: subgrid;\n}",
        ".chart-rows .entry-ease-inner {\n    display: grid;\n    overflow: visible;\n}",
        "    .chart-rows .entry-ease,\n    .chart-rows .entry-ease-inner {\n        display: contents;\n    }",
    ] {
        assert!(MAGIC_CSS.contains(rule), "magic.css lost `{rule}`");
    }
}

#[test]
fn a_row_that_grows_in_is_cut_until_it_has_its_height() {
    for rule in [
        ".chart-rows .entry-ease[data-entering] > .entry-ease-inner {\n        animation: chart-row-cut 0.25s;\n    }",
        "@keyframes chart-row-cut {\n    from,\n    80% {\n        clip-path: inset(0 -1rem);\n    }",
    ] {
        assert!(MAGIC_CSS.contains(rule), "magic.css lost `{rule}`");
    }
}
