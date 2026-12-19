//! The button scale check, shared word for word by orangui's and zwipe's guards: which rules size
//! a button, and which values stand on the scale.

/// One known exception: sheet, selector, property, and why it stays.
pub(crate) type Allowed = (&'static str, &'static str, &'static str, &'static str);

/// One declaration that breaks the rule: sheet, selector, property, value.
pub(crate) type Miss = (String, String, String, String);

/// The tail of the kit's shadow rule's selector, after the `:is()` listing every pressable class.
const SHADOW_TAIL: &str = r#"):where(button, a, [role="button"]):where(:not(:active)) {"#;

/// The scale's own tokens: steps, and each step's icon, type and side padding.
const SCALE_PREFIX: &str = "--control-";

/// Names that stand for a step of the scale. Each is set only to a scale token, which
/// [`misses`] holds too, so a button may take them.
const ALIASES: [&str; 6] = [
    "--chip-h",
    "--button-h",
    "--button-main-h",
    "--nav-square",
    "--clear-size",
    "--chip-radius",
];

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

/// `compound` with every `:not(..)`, `:where(..)` and `:has(..)` taken out.
fn without_filters(compound: &str) -> String {
    let mut out = String::new();
    let mut depth = 0_u32;
    let mut chars = compound.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        if depth == 0 {
            let rest = compound.get(at..).unwrap_or("");
            if [":not(", ":where(", ":has("]
                .iter()
                .any(|f| rest.starts_with(f))
            {
                for (_, skipped) in chars.by_ref() {
                    if skipped == '(' {
                        depth = 1;
                        break;
                    }
                }
                continue;
            }
            out.push(ch);
        } else {
            match ch {
                '(' => depth = depth.saturating_add(1),
                ')' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    out
}

/// The class names of a selector's subject, its last compound with the filters out; none for a
/// pseudo-element.
pub(crate) fn subject_classes(selector: &str) -> Vec<String> {
    let spaced = selector.replace(['>', '+', '~'], " ");
    let compounds = split_top(&spaced, char::is_whitespace);
    let Some(last) = compounds.iter().rev().find(|c| !c.trim().is_empty()) else {
        return Vec::new();
    };
    if last.contains("::") || last.contains(":before") || last.contains(":after") {
        return Vec::new();
    }
    without_filters(last)
        .split('.')
        .skip(1)
        .map(|class| {
            class
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect()
        })
        .collect()
}

/// Whether `token`, a custom property's name, is a step of the scale.
fn is_scale_token(token: &str) -> bool {
    token.starts_with(SCALE_PREFIX) || ALIASES.contains(&token)
}

/// Whether `word` is `0`, `auto` or a `var()` of a scale token, any fallback allowed.
fn on_scale(word: &str) -> bool {
    if word == "0" || word == "auto" {
        return true;
    }
    word.strip_prefix("var(")
        .and_then(|rest| rest.strip_suffix(')'))
        .and_then(|inner| inner.split(',').next())
        .is_some_and(|name| is_scale_token(name.trim()))
}

/// Whether a whole value stands on the scale, word by word; `inherit` passes a parent's on.
fn value_on_scale(value: &str) -> bool {
    let value = value.trim_end_matches("!important").trim();
    value == "inherit"
        || split_top(value, char::is_whitespace)
            .iter()
            .filter(|word| !word.is_empty())
            .all(|word| on_scale(word))
}

/// Whether `property` sizes a button.
fn sizes_a_button(property: &str) -> bool {
    matches!(property, "height" | "min-height" | "border-radius") || property.starts_with("padding")
}

/// The names a rule may set only to a scale token: each control's height, and the names that
/// stand for a step. The corner (`--chip-radius`) is a formula over the height, held by the
/// kit's radius test.
const SET_ON_SCALE: [&str; 6] = [
    "--control-h",
    "--chip-h",
    "--button-h",
    "--button-main-h",
    "--nav-square",
    "--clear-size",
];

/// The pressable classes the kit's shadow rule lists in `components`, the kit's components sheet.
pub(crate) fn buttons(components: &str) -> Vec<String> {
    let (head, _) = components
        .split_once(SHADOW_TAIL)
        .expect("the shadow rule's selector is in the kit's components.css");
    let (_, list) = head
        .rsplit_once(":is(")
        .expect("the shadow rule opens with :is(");
    split_top(list, |c| c == ',')
        .iter()
        .filter_map(|entry| entry.trim().strip_prefix('.'))
        .filter(|class| class.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .map(str::to_string)
        .collect()
}

/// Every declaration in `sheets` that sizes a button off the scale, or sets a scale token to
/// anything but a scale token.
pub(crate) fn misses(sheets: &[(&str, &str)], buttons: &[String]) -> Vec<Miss> {
    let mut found = Vec::new();
    for &(sheet, css) in sheets {
        for (selector, body) in rules(css) {
            let declarations: Vec<(String, String)> = split_top(&body, |c| c == ';')
                .iter()
                .filter_map(|d| d.split_once(':'))
                .map(|(p, v)| (p.trim().to_string(), v.trim().to_string()))
                .collect();
            for one in split_top(&selector, |c| c == ',') {
                let one = one.split_whitespace().collect::<Vec<_>>().join(" ");
                let is_button = subject_classes(&one).iter().any(|c| buttons.contains(c));
                for (property, value) in &declarations {
                    let checked = (is_button && sizes_a_button(property))
                        || SET_ON_SCALE.contains(&property.as_str());
                    if checked && !value_on_scale(value) {
                        found.push((
                            sheet.to_string(),
                            one.clone(),
                            property.clone(),
                            value.clone(),
                        ));
                    }
                }
            }
        }
    }
    found
}

/// The classes of a ? help button. Every ? stands at the scale's sm step, a page title's and a
/// drawer header's included.
const HELP_BUTTONS: [&str; 2] = ["info-button", "page-header-corner"];

/// Whether `word` sizes a ? at its sm step: `0`, `auto`, or a `var()` of `--control-sm` or of
/// the `--control-h` a ? sets to it, any fallback allowed.
fn sm_step(word: &str) -> bool {
    if word == "0" || word == "auto" {
        return true;
    }
    word.strip_prefix("var(")
        .and_then(|rest| rest.strip_suffix(')'))
        .and_then(|inner| inner.split(',').next())
        .is_some_and(|name| matches!(name.trim(), "--control-sm" | "--control-h"))
}

/// Every declaration in `sheets` that sizes a ? help button off the sm step: its height, width
/// (and their minimums) or `--control-h`.
pub(crate) fn help_misses(sheets: &[(&str, &str)]) -> Vec<Miss> {
    let mut found = Vec::new();
    for &(sheet, css) in sheets {
        for (selector, body) in rules(css) {
            for one in split_top(&selector, |c| c == ',') {
                let one = one.split_whitespace().collect::<Vec<_>>().join(" ");
                if !subject_classes(&one)
                    .iter()
                    .any(|c| HELP_BUTTONS.contains(&c.as_str()))
                {
                    continue;
                }
                for declaration in split_top(&body, |c| c == ';') {
                    let Some((property, value)) = declaration.split_once(':') else {
                        continue;
                    };
                    let (property, value) = (property.trim(), value.trim());
                    let sizes = matches!(
                        property,
                        "height" | "min-height" | "width" | "min-width" | "--control-h"
                    );
                    let value_words = value.trim_end_matches("!important").trim();
                    if sizes
                        && !split_top(value_words, char::is_whitespace)
                            .iter()
                            .filter(|word| !word.is_empty())
                            .all(|word| sm_step(word))
                    {
                        found.push((
                            sheet.to_string(),
                            one.clone(),
                            property.to_string(),
                            value.to_string(),
                        ));
                    }
                }
            }
        }
    }
    found
}

/// Fails on every miss not in `allowed`, and on every allowed entry that no longer misses.
pub(crate) fn check(found: &[Miss], allowed: &[Allowed]) {
    let listed = |miss: &Miss| {
        allowed.iter().any(|(sheet, selector, property, _)| {
            miss.0 == *sheet && miss.1 == *selector && miss.2 == *property
        })
    };
    let off: Vec<String> = found
        .iter()
        .filter(|miss| !listed(miss))
        .map(|(sheet, selector, property, value)| {
            format!("{sheet}: {selector} {{ {property}: {value} }}")
        })
        .collect();
    assert!(
        off.is_empty(),
        "no freehand button sizes: a button's height, min-height, padding or corner, and \
         --control-h or a name for a step, take only 0, auto or a scale token \
         (--control-sm/md/lg and their pad-x, icon and font steps):\n{}",
        off.join("\n")
    );
    let stale: Vec<&str> = allowed
        .iter()
        .filter(|(sheet, selector, property, _)| {
            !found
                .iter()
                .any(|m| m.0 == *sheet && m.1 == *selector && m.2 == *property)
        })
        .map(|(_, selector, _, _)| *selector)
        .collect();
    assert!(
        stale.is_empty(),
        "allowed entries that no longer break the rule; drop them: {stale:?}"
    );
}

/// Plants freehand sizes beside sizes on the scale and checks [`misses`] finds exactly the
/// freehand ones, and [`help_misses`] exactly the ? sized off the sm step.
pub(crate) fn catches_planted_sizes() {
    let buttons = vec!["btn".to_string(), "chip".to_string()];
    let planted = [(
        "planted.css",
        "/* .btn { height: 9px; } */ .row .btn { padding: 0 12px; } \
         .chip:hover { height: var(--control-sm); padding: 0 var(--control-pad-x-sm, 8px); } \
         .btn::before { height: 44px; } .btn > .icon { height: 1rem; } \
         :where(.x) { --control-h: 2rem; } .y { --clear-size: var(--control-md, 2.25rem); } \
         :root { --control-sm: 1.625rem; --nav-square: 30px; } \
         @media (hover: hover) { :is(.chip, .tag):not(.btn) { border-radius: 8px; } }",
    )];
    let found: Vec<(String, String)> = misses(&planted, &buttons)
        .into_iter()
        .map(|(_, selector, property, _)| (selector, property))
        .collect();
    let want: Vec<(String, String)> = [
        (".row .btn", "padding"),
        (":where(.x)", "--control-h"),
        (":root", "--nav-square"),
        (":is(.chip, .tag):not(.btn)", "border-radius"),
    ]
    .iter()
    .map(|(s, p)| ((*s).to_string(), (*p).to_string()))
    .collect();
    assert_eq!(found, want);
    let help = [(
        "planted.css",
        ".screen-title > .info-button { height: var(--button-h); } \
         .x .info-button { --control-h: var(--control-sm); width: var(--control-h); } \
         .y > .page-header-corner { min-width: 2.25rem; } .info-button::before { height: 44px; }",
    )];
    let help: Vec<(String, String)> = help_misses(&help)
        .into_iter()
        .map(|(_, selector, property, _)| (selector, property))
        .collect();
    assert_eq!(
        help,
        [
            (
                ".screen-title > .info-button".to_string(),
                "height".to_string()
            ),
            (
                ".y > .page-header-corner".to_string(),
                "min-width".to_string()
            ),
        ]
    );
}
