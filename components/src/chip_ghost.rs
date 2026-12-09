//! A chip, or a row of chips, while its screen loads, in the live chips' boxes.

use dioxus::prelude::*;
use zwipe_core::domain::card::scryfall_data::colors::Color;

use crate::GhostText;

/// A chip while its screen loads, such as Remove's board chip: the live chip's box around
/// `label`, in the selected chip's color when `selected`, drawn invisible and out of reach.
#[component]
pub fn ChipGhost(label: String, #[props(default)] selected: bool) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: if selected { "chip selected ghost-box" } else { "chip ghost-box" },
            tabindex: "-1",
            "aria-hidden": "true",
            span { {label} }
        }
    }
}

/// An icon button while its screen loads, in the button's own box, `class` added. It does
/// nothing.
#[component]
pub fn IconButtonGhost(#[props(default)] class: &'static str) -> Element {
    rsx! {
        span { class: "btn-action btn-icon {class} ghost-box" }
    }
}

/// One chip in a [`ChipRowGhost`]: a chip of words, picked or not, or a chip holding one color's
/// pip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChipGhostItem {
    /// A chip whose label is these words.
    Text(String),
    /// A picked chip whose label is these words, in the picked chip's color.
    Selected(String),
    /// A chip holding this color's pip.
    Pip(Color),
}

impl ChipGhostItem {
    /// A chip of `words`, [`Self::Selected`] where the loaded chip will be picked.
    pub fn words(words: impl Into<String>, selected: bool) -> Self {
        if selected {
            Self::Selected(words.into())
        } else {
            Self::Text(words.into())
        }
    }

    /// A chip whose label is `chars` characters wide.
    #[must_use]
    pub fn chars(chars: u16, selected: bool) -> Self {
        Self::words("0".repeat(usize::from(chars)), selected)
    }
}

/// A `chip-row` while its screen loads: the plain `label` as a line of ghost text (none when
/// empty), then each of `chips` in the live chip's own box with its words or pip drawn
/// invisible, so the row is the loaded row's size, then `trailing`. `class` joins `chip-row`.
#[component]
pub fn ChipRowGhost(
    #[props(default, into)] label: String,
    chips: Vec<ChipGhostItem>,
    #[props(default, into)] class: String,
    #[props(default)] trailing: Option<Element>,
) -> Element {
    let chars = u16::try_from(label.chars().count()).unwrap_or(u16::MAX);
    let class = if class.is_empty() {
        "chip-row".to_owned()
    } else {
        format!("chip-row {class}")
    };
    rsx! {
        div { class, "aria-hidden": "true",
            if chars > 0 {
                span { class: "chip-row-label", GhostText { chars } }
            }
            for (i, chip) in chips.into_iter().enumerate() {
                match chip {
                    ChipGhostItem::Text(words) => rsx! { ChipGhost { key: "{i}", label: words } },
                    ChipGhostItem::Selected(words) => rsx! { ChipGhost { key: "{i}", label: words, selected: true } },
                    ChipGhostItem::Pip(color) => rsx! {
                        button { key: "{i}", r#type: "button", class: "chip ghost-box", tabindex: "-1",
                            i { class: "ms ms-{color.to_short_name().to_lowercase()} ms-cost" }
                        }
                    },
                }
            }
            {trailing}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(component: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(component);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_chip_ghost_is_out_of_reach() {
        fn selected() -> Element {
            rsx! { ChipGhost { label: "Deck", selected: true } }
        }
        let html = render(selected);
        assert!(html.contains("chip selected ghost-box"), "{html}");
        assert!(html.contains("tabindex=\"-1\""), "{html}");
    }

    /// A row's label is plain text, so its ghost is a text line, never a box.
    #[test]
    fn a_row_ghost_labels_with_a_text_line() {
        fn row() -> Element {
            rsx! {
                ChipRowGhost {
                    label: "Show",
                    chips: vec![ChipGhostItem::words("All", true), ChipGhostItem::Pip(Color::Red)],
                }
            }
        }
        let html = render(row);
        assert!(
            html.contains("<span class=\"chip-row-label\"><span class=\"skeleton-bar ghost-text\""),
            "{html}"
        );
        assert!(!html.contains("chip-row-label ghost-box"), "{html}");
        assert!(html.contains("ms-r ms-cost"), "{html}");
    }
}
