//! The set chip every card carries: the card's set symbol, drawn in the text color, then the set code. A tap opens the set's page.
//!
//! The symbol comes from the set catalog the client caches, keyed by the card's set code, so card replies carry nothing extra. A client opts in by providing [`SetChips`] at its root; without it, or before the catalog loads, the chip shows the code alone, and without it the chip is plain text.

use dioxus::prelude::*;
use zwipe_ui::stores::catalog::Catalog;

/// What the set chips read: the client's catalog and the way it opens a set's page. `Copy`; provide one at the root with `use_context_provider`.
#[derive(Debug, Clone, Copy)]
pub struct SetChips {
    /// The client's catalog cache, whose set catalog holds each set's symbol.
    pub catalog: Signal<Catalog>,
    /// Opens the page of the set with this code.
    pub open: Callback<String>,
}

/// Provides the set chips under a set's own page. A chip of the page's set (`own`, the set's code)
/// goes back to the page: `back` while the page swipes its cards, nothing on the page itself, so
/// the chip never stacks the set's page on itself. Any other set opens as the chips above do.
pub fn use_set_page_chips(swiping: bool, own: Callback<(), String>, back: Callback<()>) {
    let chips = use_context::<SetChips>();
    let mut swiping_now = use_signal(|| swiping);
    use_effect(use_reactive!(|swiping| swiping_now.set(swiping)));
    use_context_provider(move || SetChips {
        catalog: chips.catalog,
        open: Callback::new(move |code: String| {
            if !own.call(()).eq_ignore_ascii_case(&code) {
                chips.open.call(code);
            } else if *swiping_now.peek() {
                back.call(());
            }
        }),
    });
}

/// The stacked-cards glyph that stands for Sets: a solid card with the edges of two
/// more behind it. A generic mark, drawn in the text color like the search glass.
pub const SETS_GLYPH: &str = "M4.5 9H12.5Q15 9 15 11.5V19.5Q15 22 12.5 22H4.5Q2 22 2 19.5V11.5Q2 9 4.5 9ZM6.5 5.5H16Q18.5 5.5 18.5 8V17.5Q18.5 18.5 17.5 18.5Q16.5 18.5 16.5 17.5V8.5Q16.5 7.5 15.5 7.5H6.5Q5.5 7.5 5.5 6.5Q5.5 5.5 6.5 5.5ZM10 2H19.5Q22 2 22 4.5V14Q22 15 21 15Q20 15 20 14V5Q20 4 19 4H10Q9 4 9 3Q9 2 10 2Z";

/// The stacked-cards glyph at `class`'s size, filled in the text color.
#[component]
pub fn SetsGlyph(#[props(default = "action-dock-icon".to_string())] class: String) -> Element {
    rsx! {
        svg {
            class: "{class} sets-glyph",
            view_box: "0 0 24 24",
            xmlns: "http://www.w3.org/2000/svg",
            "aria-hidden": "true",
            path { d: SETS_GLYPH }
        }
    }
}

/// The set symbol for `icon` alone, tinted to the text color through a mask, at the chip's text size.
#[component]
pub fn SetSymbol(icon: String) -> Element {
    rsx! {
        span {
            class: "set-symbol",
            "aria-hidden": "true",
            style: "--set-icon: url(\"{icon}\");",
        }
    }
}

/// The chip for the set with the code `code` (`"dsk"`), named `name` for a screen reader. Inside a swipe card it keeps a press from starting a drag.
#[component]
pub fn SetChip(
    code: String,
    #[props(default)] name: Option<String>,
    #[props(default)] class: Option<String>,
) -> Element {
    let chips = try_use_context::<SetChips>();
    let label = code.to_uppercase();
    let icon = set_icon(chips, &code);
    let mut classes = String::from("set-chip");
    if let Some(extra) = class {
        classes.push(' ');
        classes.push_str(&extra);
    }
    let aria = name.map_or_else(|| label.clone(), |name| format!("{name}, {label}"));
    let body = rsx! {
        if let Some(icon) = icon {
            SetSymbol { icon }
        }
        span { class: "set-chip-code", "{label}" }
    };
    let Some(chips) = chips else {
        return rsx! {
            span { class: "{classes}", "aria-label": "{aria}", {body} }
        };
    };
    rsx! {
        button {
            r#type: "button",
            class: "{classes}",
            "aria-label": "{aria}",
            "data-set-chip": "{code}",
            // A press on the chip belongs to the chip, not to a swipe card or row under it.
            onpointerdown: move |event| event.stop_propagation(),
            onpointerup: move |event| event.stop_propagation(),
            onmousedown: move |event| event.stop_propagation(),
            ontouchstart: move |event| event.stop_propagation(),
            ondoubleclick: move |event| event.stop_propagation(),
            onclick: move |event| {
                event.stop_propagation();
                chips.open.call(code.clone());
            },
            {body}
        }
    }
}

/// The symbol of the set with the code `code` from the catalog in `chips`, once it has loaded.
fn set_icon(chips: Option<SetChips>, code: &str) -> Option<String> {
    chips.and_then(|chips| {
        chips
            .catalog
            .read()
            .catalog_set(code)
            .map(|set| set.icon_svg_uri.clone())
    })
}

/// The set with the code `code` as read-only text: its symbol and its full `name` in the text
/// color, then its code in the muted color after a space (`Throne of Eldraine ELD`). Unlike
/// [`SetChip`] it never opens the set's page. A name too long for its row ends in an ellipsis and
/// the code stays whole.
#[component]
pub fn SetLabel(code: String, name: String) -> Element {
    let icon = set_icon(try_use_context::<SetChips>(), &code);
    let label = code.to_uppercase();
    rsx! {
        span { class: "set-chip set-label",
            if let Some(icon) = icon {
                SetSymbol { icon }
            }
            span { class: "set-label-name", "{name}" }
            span { class: "set-chip-code", "{label}" }
        }
    }
}
