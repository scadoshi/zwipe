//! Every pip in a mana cost sits one `--pip-gap` from its neighbor. The gap is the container's
//! `gap`, so no rule may put a margin on a pip, and every cost is drawn through `ManaCost`, the
//! one component that sets it.

#![expect(
    clippy::expect_used,
    reason = "a test: the shared sheet parser's shadow-rule lookup expects the kit's rule"
)]

#[path = "support/button_scale.rs"]
#[expect(dead_code, reason = "a test: this check uses the sheet parsing only")]
mod button_scale;

use button_scale::rules;

const MAGIC: &str = include_str!("../assets/magic.css");
const CARD_DETAILS: &str = include_str!("../src/card_details.rs");
const CARD_PROXY: &str = include_str!("../src/card_proxy.rs");

/// The one mana-cost gap.
#[test]
fn one_gap_token_of_three_pixels() {
    let set = rules(MAGIC)
        .into_iter()
        .any(|(s, body)| s.trim() == ":root" && body.replace(' ', "").contains("--pip-gap:3px"));
    assert!(set, "--pip-gap is 3px on :root");
}

/// The containers of pips take the gap, and none of their pips takes a margin.
#[test]
fn pip_runs_use_the_gap_and_no_pip_has_a_margin() {
    for selector in [".mana-cost", ".card-row-colors", ".identity-pips"] {
        let found = rules(MAGIC).into_iter().any(|(s, body)| {
            s.trim() == selector && body.replace(' ', "").contains("gap:var(--pip-gap)")
        });
        assert!(found, "{selector} sets gap: var(--pip-gap)");
    }
    for (selector, body) in rules(MAGIC) {
        let pip = selector.contains(".ms") || selector.contains("ms-cost");
        let margin = body
            .split(';')
            .filter_map(|d| d.split_once(':'))
            .any(|(p, _)| p.trim().starts_with("margin"));
        let inline_symbol =
            selector.trim() == ".oracle-sym" || selector.trim() == ".mana-cost .oracle-sym";
        assert!(
            !(pip && margin) || inline_symbol,
            "a margin on a pip, not the container's gap: {selector}"
        );
    }
}

/// Every mana cost goes through `ManaCost`, never `OracleText` with a cost class.
#[test]
fn every_cost_is_drawn_by_mana_cost() {
    for (file, source) in [
        ("card_details.rs", CARD_DETAILS),
        ("card_proxy.rs", CARD_PROXY),
    ] {
        for line in source.lines() {
            assert!(
                !(line.contains("OracleText {") && line.contains("cost")),
                "{file}: a cost drawn without ManaCost: {line}"
            );
        }
    }
    assert!(CARD_DETAILS.contains("ManaCost { text: cost"));
    assert!(CARD_PROXY.contains("ManaCost { text: cost"));
}
