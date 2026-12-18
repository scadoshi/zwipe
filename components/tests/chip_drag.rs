//! The chip row's drag helper stretches a row past its end by a rubber band that firms up toward
//! a cap: the stretch only grows with the drag, never reaches the cap, and the cap is the one the
//! helper names. The test reads the constants out of the script and runs the same curve.

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "a test: a missing or odd constant in the script is the failure"
)]

const SCRIPT: &str = include_str!("../assets/chip_drag.js");

/// The number a `const NAME = <number>;` line in the script holds.
fn constant(name: &str) -> f64 {
    let prefix = format!("const {name} = ");
    let line = SCRIPT
        .lines()
        .find_map(|line| line.trim().strip_prefix(prefix.as_str()))
        .unwrap_or_else(|| panic!("chip_drag.js has no `{prefix}...;` line"));
    line.trim_end_matches(';')
        .parse()
        .unwrap_or_else(|_| panic!("`{name}` is not a plain number: {line}"))
}

/// The helper's `rubber`: what a drag of `past` px beyond the end shows.
fn rubber(past: f64) -> f64 {
    let cap = constant("MAX_STRETCH");
    cap * past / (past + constant("STRETCH_REACH"))
}

#[test]
fn script_states_the_curve_this_test_runs() {
    assert!(
        SCRIPT.contains("(MAX_STRETCH * past) / (past + STRETCH_REACH)"),
        "chip_drag.js changed its rubber band: update this test's curve with it"
    );
}

#[test]
fn the_held_stretch_is_capped_near_80px() {
    let cap = constant("MAX_STRETCH");
    assert!((60.0..=90.0).contains(&cap), "cap {cap}px is not near 80px");
    for past in [0.0, 1.0, 50.0, 400.0, 2000.0, 100_000.0] {
        let shown = rubber(past);
        assert!(shown < cap, "{past}px drag showed {shown}px, past the cap");
        assert!(shown >= 0.0);
    }
}

#[test]
fn the_stretch_only_grows_with_the_drag_and_firms_up() {
    let mut last = rubber(0.0);
    let mut last_gain = f64::INFINITY;
    for past in (10..=2000).step_by(10) {
        let shown = rubber(f64::from(past));
        assert!(shown > last, "stretch fell or stalled at {past}px");
        let gain = shown - last;
        assert!(gain < last_gain, "the band stopped firming up at {past}px");
        last = shown;
        last_gain = gain;
    }
}

#[test]
fn the_spring_settles_inside_the_half_second_budget() {
    let settle_ms = 7.5 / (1.0 / constant_ratio("SPRING_RATE"));
    assert!(
        settle_ms <= 600.0,
        "a full stretch takes {settle_ms}ms to settle"
    );
}

/// The `N` in a `const NAME = 1 / N;` line.
fn constant_ratio(name: &str) -> f64 {
    let prefix = format!("const {name} = 1 / ");
    let line = SCRIPT
        .lines()
        .find_map(|line| line.trim().strip_prefix(prefix.as_str()))
        .unwrap_or_else(|| panic!("chip_drag.js has no `{prefix}...;` line"));
    line.trim_end_matches(';').parse().expect("a plain number")
}
