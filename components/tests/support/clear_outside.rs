//! The field clear check, shared word for word by orangui's and zwipe's guards: a field's clear ×
//! stands outside the field's box, in the clear wrap's second column, and no rule lays it over
//! the field or makes room for it inside the box.

/// One declaration that puts a clear inside its field: sheet, selector, property, value.
pub(crate) type Miss = (String, String, String, String);

/// The classes a clear button wears: the kit's field clear, and zwipe's `ClearX` on it.
const CLEARS: [&str; 2] = [".input-clear-btn", ".clear-x"];

/// The kit's wrap holding a field and its clear.
const WRAP: &str = ".input-clear-wrap";

/// Names whose room is a clear's room: a field padded by one makes space for a × in its box.
const CLEAR_ROOM: [&str; 3] = ["clear-size", "clear-inset", "tool-field-x"];

/// `css` with its comments removed.
fn without_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some((before, after)) = rest.split_once("/*") {
        out.push_str(before);
        rest = after.split_once("*/").map_or("", |(_, tail)| tail);
    }
    out.push_str(rest);
    out
}

/// Every style rule in `css` as its selector and declarations, at any depth of `@media` or
/// `@supports`; an at-rule's own prelude is no rule.
pub(crate) fn rules(css: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut open: Vec<String> = Vec::new();
    let mut text = String::new();
    for ch in without_comments(css).chars() {
        match ch {
            '{' => {
                open.push(text.trim().to_string());
                text.clear();
            }
            '}' => {
                if let Some(prelude) = open.pop()
                    && !prelude.starts_with('@')
                    && text.contains(':')
                {
                    out.push((prelude, text.clone()));
                }
                text.clear();
            }
            _ => text.push(ch),
        }
    }
    out
}

/// `text` split at each character `sep` accepts outside parentheses.
fn split_top(text: &str, sep: impl Fn(char) -> bool) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0_u32;
    let mut part = String::new();
    for ch in text.chars() {
        match ch {
            '(' => depth = depth.saturating_add(1),
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 && sep(ch) {
            parts.push(std::mem::take(&mut part));
        } else {
            part.push(ch);
        }
    }
    parts.push(part);
    parts
}

/// A selector's last compound, its subject; empty for a pseudo-element, which is a hit area or a
/// mark and never the button.
fn subject(selector: &str) -> String {
    let spaced = selector.replace(['>', '+', '~'], " ");
    let last = split_top(&spaced, char::is_whitespace)
        .into_iter()
        .rev()
        .find(|c| !c.trim().is_empty())
        .unwrap_or_default();
    if last.contains("::") || last.contains(":before") || last.contains(":after") {
        return String::new();
    }
    last
}

/// `subject` with its `:not()` and `:has()` taken out, so a clear named only as what a subject
/// lacks or holds is not the subject.
fn without_negations(subject: &str) -> String {
    let mut out = String::new();
    let mut depth = 0_u32;
    let mut skip_from = None;
    for (at, ch) in subject.char_indices() {
        if depth == 0 {
            let rest = subject.get(at..).unwrap_or("");
            if skip_from.is_none() && (rest.starts_with(":not(") || rest.starts_with(":has(")) {
                skip_from = Some(at);
            }
        }
        match ch {
            '(' => depth = depth.saturating_add(1),
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 && skip_from.take().is_some() {
                    continue;
                }
            }
            _ => {}
        }
        if skip_from.is_none() {
            out.push(ch);
        }
    }
    out
}

/// Each declaration of `body` as a lowercase property and its value.
fn declarations(body: &str) -> Vec<(String, String)> {
    split_top(body, |c| c == ';')
        .into_iter()
        .filter_map(|decl| {
            let (property, value) = decl.split_once(':')?;
            Some((property.trim().to_lowercase(), value.trim().to_string()))
        })
        .filter(|(property, _)| !property.is_empty())
        .collect()
}

/// Whether `value` holds a negative length, as a margin pulling the × back over its field.
fn negative(value: &str) -> bool {
    value
        .split_whitespace()
        .any(|word| word.starts_with('-') && !word.starts_with("--"))
        || value.contains("* -1")
        || value.contains("-1 *")
}

/// Why a declaration on a clear button inside a wrap lays it over the field, if it does.
fn clear_in_wrap_miss(property: &str, value: &str) -> bool {
    match property {
        "inset" | "top" | "right" | "bottom" | "left" | "inset-inline" | "inset-inline-end"
        | "justify-self" | "place-self" => true,
        "grid-area" | "grid-column" | "grid-column-start" => {
            let start = value.split('/').next().unwrap_or("").trim();
            let column = if property == "grid-area" {
                value.split('/').nth(1).unwrap_or("").trim()
            } else {
                start
            };
            column != "2"
        }
        "transform" | "translate" => value != "none",
        "margin" | "margin-left" | "margin-inline" | "margin-inline-start" => negative(value),
        _ => false,
    }
}

/// Every declaration across `sheets` that puts a clear inside its field's box: a clear button
/// positioned out of the flow anywhere, a clear in a wrap moved into the field's cell or over it,
/// a field in a wrap padded to make room for a ×, or a wrap of one column.
pub(crate) fn misses(sheets: &[(&str, &str)]) -> Vec<Miss> {
    let mut found = Vec::new();
    for (sheet, css) in sheets {
        for (prelude, body) in rules(css) {
            for selector in split_top(&prelude, |c| c == ',') {
                let selector = selector.trim().to_string();
                let subject = subject(&selector);
                let own = without_negations(&subject);
                let is_clear = CLEARS.iter().any(|class| own.contains(class));
                let within_wrap = selector.contains(WRAP);
                let the_wrap = own.contains(WRAP);
                let is_field = within_wrap && !is_clear && !the_wrap;
                for (property, value) in declarations(&body) {
                    let miss = if is_clear {
                        (property == "position"
                            && ["absolute", "fixed", "sticky"]
                                .iter()
                                .any(|p| value.contains(p)))
                            || (within_wrap && clear_in_wrap_miss(&property, &value))
                    } else if the_wrap {
                        property == "grid-template-columns"
                            && split_top(&value, char::is_whitespace)
                                .iter()
                                .filter(|t| !t.is_empty())
                                .count()
                                < 2
                    } else if is_field {
                        property.starts_with("padding")
                            && !property.ends_with("left")
                            && !property.ends_with("start")
                            && CLEAR_ROOM.iter().any(|name| value.contains(name))
                    } else {
                        false
                    };
                    if miss {
                        found.push(((*sheet).to_string(), selector.clone(), property, value));
                    }
                }
            }
        }
    }
    found
}

/// Fails on every miss, naming each rule.
pub(crate) fn check(found: &[Miss]) {
    let lines: Vec<String> = found
        .iter()
        .map(|(sheet, selector, property, value)| {
            format!("{sheet}: {selector} {{ {property}: {value} }}")
        })
        .collect();
    assert!(
        lines.is_empty(),
        "a field's clear × sits outside the box, in the wrap's second column, never laid over \
         the field or given room inside it (house rules, \"Field clears sit outside the box\"):\n{}",
        lines.join("\n")
    );
}

/// The kit's own wrap puts the × in a second column: two columns, the × in the second, so the
/// field's box ends before the × starts. Returns what is off.
pub(crate) fn kit_layout_misses(components: &str) -> Vec<String> {
    let all = rules(components);
    let find = |selector: &str, property: &str| {
        all.iter()
            .filter(|(prelude, _)| prelude.trim() == selector)
            .flat_map(|(_, body)| declarations(body))
            .find(|(p, _)| p == property)
            .map(|(_, v)| v)
    };
    let mut off = Vec::new();
    match find(WRAP, "grid-template-columns") {
        Some(v) if v == "minmax(0, 1fr) auto" => {}
        other => off.push(format!(
            "{WRAP} {{ grid-template-columns }} is {other:?}, want the field's column then the ×'s"
        )),
    }
    match find(".input-clear-wrap > .input-clear-btn", "grid-area") {
        Some(v) if v == "1 / 2" => {}
        other => off.push(format!(
            ".input-clear-wrap > .input-clear-btn {{ grid-area }} is {other:?}, want 1 / 2, the column beside the field"
        )),
    }
    off
}

/// Plants each way of putting a clear inside its field beside layouts that keep it outside, and
/// checks [`misses`] finds exactly the planted ones.
pub(crate) fn catches_planted_clears() {
    let planted = [(
        "planted.css",
        "/* .input-clear-wrap > .input-clear-btn { position: absolute; } */ \
         .a .input-clear-wrap > .input-clear-btn { justify-self: end; } \
         .b .input-clear-wrap > .input-clear-btn { grid-area: 1 / 1; } \
         .c .input-clear-wrap.has-text > :first-child { padding-right: calc(var(--clear-size) + 4px); } \
         .d .input-clear-wrap { grid-template-columns: minmax(0, 1fr); } \
         .e .label-row > .clear-x { position: absolute; right: 0; } \
         .f .input-clear-wrap > .input-clear-btn { margin-left: calc(-1 * var(--clear-size)); } \
         .ok .input-clear-wrap > .input-clear-btn { grid-area: 1 / 2; margin-left: var(--space-2); } \
         .ok .input-clear-wrap { grid-template-columns: minmax(0, 1fr) auto; } \
         .ok .input-clear-wrap > .input-clear-btn::before { position: absolute; inset: -9px; } \
         .ok .input-clear-wrap > :first-child { padding-right: var(--space-2); } \
         .ok .input-clear-wrap:not(.has-text) > .input-clear-btn { width: 0; } \
         .ok .tag-chip > .clear-x { position: relative; }",
    )];
    let found: Vec<(String, String)> = misses(&planted)
        .into_iter()
        .map(|(_, selector, property, _)| (selector, property))
        .collect();
    let want: Vec<(String, String)> = [
        (".a .input-clear-wrap > .input-clear-btn", "justify-self"),
        (".b .input-clear-wrap > .input-clear-btn", "grid-area"),
        (
            ".c .input-clear-wrap.has-text > :first-child",
            "padding-right",
        ),
        (".d .input-clear-wrap", "grid-template-columns"),
        (".e .label-row > .clear-x", "position"),
        (".f .input-clear-wrap > .input-clear-btn", "margin-left"),
    ]
    .iter()
    .map(|(s, p)| ((*s).to_string(), (*p).to_string()))
    .collect();
    assert_eq!(found, want, "the planted clears, and only those");
    let old_kit = ".input-clear-wrap { display: grid; grid-template-columns: minmax(0, 1fr); } \
                   .input-clear-wrap > * { grid-area: 1 / 1; } \
                   .input-clear-wrap > .input-clear-btn { justify-self: end; }";
    assert_eq!(
        kit_layout_misses(old_kit).len(),
        2,
        "a one-cell wrap with the × over the field's end is caught"
    );
}
