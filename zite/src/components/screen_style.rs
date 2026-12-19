//! The app's screen rules on zwipe.net, scoped to the places that draw the app's screens: Home's
//! demo and the Sets pages. zite loads none of the app's sheets site-wide, so the rest of the site
//! never takes them.

use std::sync::LazyLock;

use components::{APP_CSS, DECK_PAGE_CSS, FILTER_CSS, SCREENS_CSS};
use dioxus::prelude::*;

/// Where the screen rules apply: Home's demo screen and the layer its sheets open in, and a Sets
/// page's screen and its layer.
const SCOPE: &str = ".home-demo-screen, .home-demo-layer, .zite-screen, .zite-layer";

/// The app's screen rules inside [`SCOPE`]: every `@keyframes` lifted out, since a scope cannot
/// hold one, the font `@import` dropped (the site loads the mana font itself) and the rest inside
/// the scope.
static SCOPED_CSS: LazyLock<String> = LazyLock::new(|| scoped_css(SCREENS_CSS, SCOPE));

/// Where the kit's field rules start and end in [`APP_CSS`]: its Inputs section, up to its Labels
/// section.
const KIT_INPUTS_START: &str = "/* ---- Inputs ---- */";
/// See [`KIT_INPUTS_START`].
const KIT_INPUTS_END: &str = "/* ---- Labels";

/// The kit's field rules (`.input`, the 36px `.input-compact` and the fields in a sheet), which
/// the apps take from [`APP_CSS`] and zite, loading none of it, otherwise lacks, so the card
/// filter's text fields would draw as the browser's. Nested under `:where(SCOPE)` rather than
/// `@scope`: a scoped rule beats an unscoped one of equal weight wherever it loads, and the
/// filter's own field rules (`.input-narrow`) must still override these as they do in the apps.
static KIT_INPUTS_CSS: LazyLock<String> = LazyLock::new(|| kit_inputs_css(APP_CSS, SCOPE));

/// The Inputs section of the kit's `css`, nested under `:where(scope)`; empty when the section's
/// markers are missing.
fn kit_inputs_css(css: &str, scope: &str) -> String {
    let section = section(css, KIT_INPUTS_START, KIT_INPUTS_END);
    format!(":where({scope}) {{\n{section}\n}}\n")
}

/// The part of `css` from `start` up to `end`; empty when either marker is missing.
fn section<'css>(css: &'css str, start: &str, end: &str) -> &'css str {
    css.find(start)
        .and_then(|at| css.get(at..))
        .and_then(|from| from.find(end).and_then(|stop| from.get(..stop)))
        .unwrap_or_default()
}

/// Where the header bar's section title rules ([`HeaderTitle`](fn@components::HeaderTitle)) start
/// and end in [`SCREENS_CSS`].
const HEADER_TITLE_START: &str = "/* A section's title in the header bar (HeaderTitle)";
/// See [`HEADER_TITLE_START`].
const HEADER_TITLE_END: &str = "/* The card page (CardColumn)";

/// The web app's header title rules, which zite's nav draws its titled pages' titles with at the
/// fold, unscoped since the nav sits outside every screen.
#[component]
pub(crate) fn HeaderTitleStyle() -> Element {
    let css = section(SCREENS_CSS, HEADER_TITLE_START, HEADER_TITLE_END);
    rsx! {
        document::Style { {css} }
    }
}

/// The deck page's card rules (the Stacks grid the Sets pages' cards sit in, and the details
/// drawer with no scrim), scoped to the Sets pages only.
const SETS_SCOPE: &str = ".zite-screen, .zite-layer";

/// [`DECK_PAGE_CSS`] inside [`SETS_SCOPE`].
static DECK_PAGE_SCOPED: LazyLock<String> = LazyLock::new(|| scoped_css(DECK_PAGE_CSS, SETS_SCOPE));

/// Where Home's demo takes the deck page's rules: the layer its sheets open in, which holds a
/// tag's examples from the demo's filter. The demo's own stack sits outside it and keeps the
/// site's sizes.
const DEMO_EXAMPLES_SCOPE: &str = ".home-demo-layer";

/// [`DECK_PAGE_CSS`] inside [`DEMO_EXAMPLES_SCOPE`].
static DEMO_EXAMPLES_SCOPED: LazyLock<String> =
    LazyLock::new(|| scoped_css(DECK_PAGE_CSS, DEMO_EXAMPLES_SCOPE));

/// `css` with its comments dropped, its `@keyframes` blocks first, its `@import`s gone and the
/// rest inside `@scope (scope)`.
fn scoped_css(css: &str, scope: &str) -> String {
    let mut plain = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(open) = rest.find("/*") {
        plain.push_str(rest.get(..open).unwrap_or_default());
        let after = rest.get(open..).unwrap_or_default();
        rest = after
            .find("*/")
            .and_then(|close| after.get(close.saturating_add(2)..))
            .unwrap_or_default();
    }
    plain.push_str(rest);

    let mut keyframes = String::new();
    let mut scoped = String::with_capacity(plain.len());
    let mut rest = plain.as_str();
    loop {
        let next = [rest.find("@keyframes"), rest.find("@import")]
            .into_iter()
            .flatten()
            .min();
        let Some(at) = next else {
            scoped.push_str(rest);
            break;
        };
        scoped.push_str(rest.get(..at).unwrap_or_default());
        let from = rest.get(at..).unwrap_or_default();
        if from.starts_with("@import") {
            rest = from
                .find(';')
                .and_then(|end| from.get(end.saturating_add(1)..))
                .unwrap_or_default();
            continue;
        }
        let end = block_end(from).unwrap_or(from.len());
        keyframes.push_str(from.get(..end).unwrap_or_default());
        keyframes.push('\n');
        rest = from.get(end..).unwrap_or_default();
    }
    format!("{keyframes}\n@scope ({scope}) {{\n{scoped}\n}}\n")
}

/// The byte just past the brace that closes the first block in `css`.
fn block_end(css: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (at, ch) in css.char_indices() {
        match ch {
            '{' => depth = depth.saturating_add(1),
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(at.saturating_add(1));
                }
            }
            _ => {}
        }
    }
    None
}

/// The kit's field rules ([`KIT_INPUTS_CSS`]), the scoped screen rules ([`SCOPED_CSS`]) and the
/// card filter's, in the apps' order, in a component of their own that never redraws, since a
/// style element's content can't change once it is in.
#[component]
pub(crate) fn ScreenStyle() -> Element {
    let inputs = KIT_INPUTS_CSS.as_str();
    let css = SCOPED_CSS.as_str();
    rsx! {
        document::Style { {inputs} }
        document::Style { {css} }
        document::Style { {FILTER_CSS} }
    }
}

/// The deck page's card rules on a Sets page ([`DECK_PAGE_SCOPED`]), after [`ScreenStyle`].
#[component]
pub(crate) fn DeckPageStyle() -> Element {
    let css = DECK_PAGE_SCOPED.as_str();
    rsx! {
        document::Style { {css} }
    }
}

/// The deck page's rules for a tag's examples over Home's demo ([`DEMO_EXAMPLES_SCOPED`]), after
/// [`ScreenStyle`].
#[component]
pub(crate) fn DemoExamplesStyle() -> Element {
    let css = DEMO_EXAMPLES_SCOPED.as_str();
    rsx! {
        document::Style { {css} }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_title_rules_are_found_in_the_screen_rules() {
        let css = section(SCREENS_CSS, HEADER_TITLE_START, HEADER_TITLE_END);
        assert!(css.contains(".header-title-text {"), "{css}");
        assert!(!css.contains(".card-page"), "{css}");
    }

    #[test]
    fn keyframes_leave_the_scope_and_imports_go() {
        let css = "@import url(x.css);\n/* a note */\n.a { color: red; }\n@keyframes spin { from { opacity: 0; } to { opacity: 1; } }\n.b { color: blue; }";
        let out = scoped_css(css, ".s");
        let scope_at = out.find("@scope (.s)").unwrap();
        assert!(out.find("@keyframes spin").unwrap() < scope_at, "{out}");
        assert!(!out.contains("@import") && !out.contains("a note"), "{out}");
        assert!(
            out.get(scope_at..).unwrap().contains(".a { color: red; }"),
            "{out}"
        );
    }

    #[test]
    fn the_kit_s_field_rules_are_found_and_nested_under_the_scope() {
        let out = kit_inputs_css(APP_CSS, ".s");
        assert!(out.starts_with(":where(.s) {"), "{out}");
        for rule in [".input {", ".input-compact {", ".input:focus {"] {
            assert!(out.contains(rule), "missing {rule} in {out}");
        }
        assert!(
            !out.contains(".label {") && !out.contains(".hint-"),
            "{out}"
        );
    }
}
