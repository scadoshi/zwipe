//! Neighboring symbols in oracle text ({E}{E}{E}, {C}{C}) sit one `--pip-gap` apart, the same
//! token a mana cost's pips use. The gap is the run's `gap`, never a margin on a glyph, and
//! `OracleText` draws every symbol inside a run.

#![expect(
    clippy::expect_used,
    reason = "a test: the shared sheet parser's shadow-rule lookup expects the kit's rule"
)]

#[path = "support/button_scale.rs"]
#[expect(dead_code, reason = "a test: this check uses the sheet parsing only")]
mod button_scale;

use button_scale::rules;

const MAGIC: &str = include_str!("../assets/magic.css");
const ORACLE_TEXT: &str = include_str!("../src/oracle_text.rs");

/// The run spaces its glyphs with the mana cost's gap token, as an inline flex row.
#[test]
fn a_symbol_run_takes_the_pip_gap() {
    let found = rules(MAGIC).into_iter().any(|(s, body)| {
        let body = body.replace(' ', "");
        s.trim() == ".oracle-sym-run"
            && body.contains("display:inline-flex")
            && body.contains("gap:var(--pip-gap)")
    });
    assert!(
        found,
        ".oracle-sym-run sets display: inline-flex and gap: var(--pip-gap)"
    );
}

/// No rule puts a margin on an oracle glyph; only the run takes one, to the text around it.
#[test]
fn no_glyph_takes_a_margin() {
    for (selector, body) in rules(MAGIC) {
        let glyph = selector.split(',').any(|s| {
            s.split([' ', '>'])
                .any(|part| part.contains(".oracle-sym") && !part.contains(".oracle-sym-run"))
        });
        let margin = body
            .split(';')
            .filter_map(|d| d.split_once(':'))
            .any(|(p, _)| p.trim().starts_with("margin"));
        assert!(
            !(glyph && margin),
            "a margin on an oracle glyph, not the run's gap: {selector}"
        );
    }
}

/// `OracleText` draws its glyphs inside a run.
#[test]
fn oracle_text_wraps_symbols_in_a_run() {
    assert!(ORACLE_TEXT.contains(r#"class: "oracle-sym-run""#));
    assert!(ORACLE_TEXT.contains("Segment::Symbols(run) =>"));
}
