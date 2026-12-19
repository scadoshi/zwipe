//! Renders MTG oracle text, replacing `{symbol}` tokens (mana, tap, energy, …)
//! with [Mana-font](https://mana.andrewgioia.com) glyphs.

use dioxus::prelude::*;

/// A parsed slice of oracle text.
enum Segment {
    /// Literal text (newlines preserved by the container's `white-space`).
    Text(String),
    /// A run of neighboring symbols, each a Mana-font class suffix, e.g. `u`, `tap`, `e`, `wu`,
    /// `2w`.
    Symbols(Vec<String>),
}

/// Splits oracle text into literal runs and runs of `{...}` symbol tokens; symbols with nothing
/// between them share one run.
fn parse(text: &str) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('{') {
        buf.push_str(before);
        if let Some((symbol, after_close)) = after.split_once('}') {
            if !buf.is_empty() {
                out.push(Segment::Text(std::mem::take(&mut buf)));
            }
            match out.last_mut() {
                Some(Segment::Symbols(run)) => run.push(symbol_class(symbol)),
                _ => out.push(Segment::Symbols(vec![symbol_class(symbol)])),
            }
            rest = after_close;
        } else {
            // Unterminated brace: keep the remainder as literal text.
            buf.push('{');
            buf.push_str(after);
            rest = "";
        }
    }
    buf.push_str(rest);
    if !buf.is_empty() {
        out.push(Segment::Text(buf));
    }
    out
}

/// Maps a Scryfall symbol body (no braces) to a Mana-font class suffix:
/// lowercase, slashes dropped (`W/U` -> `wu`), with the tap/untap specials.
fn symbol_class(sym: &str) -> String {
    let s = sym.to_ascii_lowercase().replace('/', "");
    match s.as_str() {
        "t" => "tap".to_string(),
        "q" => "untap".to_string(),
        _ => s,
    }
}

/// Oracle text with mana/tap/energy/etc. symbols rendered as glyphs. Each run of neighboring
/// symbols is one `.oracle-sym-run`, so its glyphs sit one `--pip-gap` apart like a mana cost's.
#[component]
pub fn OracleText(text: String, class: String) -> Element {
    // Scryfall separates abilities with a single newline, which reads cramped.
    // Double them so each ability gets a blank line between it and the next.
    let text = text.replace('\n', "\n\n");
    rsx! {
        p { class: "{class}",
            for (i, seg) in parse(&text).into_iter().enumerate() {
                match seg {
                    Segment::Text(t) => rsx! { span { key: "{i}", "{t}" } },
                    Segment::Symbols(run) => rsx! {
                        span { key: "{i}", class: "oracle-sym-run",
                            for c in run {
                                i { class: "ms ms-{c} ms-cost ms-shadow oracle-sym" }
                            }
                        }
                    },
                }
            }
        }
    }
}

/// A mana cost: its `{...}` symbols as pips, exactly one `--pip-gap` apart whatever the pips
/// are. Every cost shown anywhere draws through this, so the gap is set once.
#[component]
pub fn ManaCost(text: String, class: String) -> Element {
    rsx! {
        OracleText { text, class: "{class} mana-cost" }
    }
}

#[cfg(test)]
mod tests {
    use super::{Segment, parse};

    /// The symbol runs of `text`, as Mana-font class suffixes.
    fn runs(text: &str) -> Vec<Vec<String>> {
        parse(text)
            .into_iter()
            .filter_map(|seg| match seg {
                Segment::Symbols(run) => Some(run),
                Segment::Text(_) => None,
            })
            .collect()
    }

    #[test]
    fn neighboring_symbols_share_one_run() {
        assert_eq!(runs("Pay {E}{E}{E}: draw."), [["e", "e", "e"]]);
        assert_eq!(runs("{T}: Add {C}{C}."), vec![vec!["tap"], vec!["c", "c"]]);
    }

    #[test]
    fn text_between_symbols_splits_the_run() {
        assert_eq!(
            runs("{T}, Pay {E} {E}"),
            vec![vec!["tap"], vec!["e"], vec!["e"]]
        );
    }
}
