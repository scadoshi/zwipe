//! Edit deck while the deck loads: the form's shape with no words in it.

use dioxus::prelude::*;

/// What a ghost field holds under its label row.
#[derive(Debug, Clone, PartialEq)]
enum Ghost {
    /// A filled text box with its clear x beside it.
    Field,
    /// A tag field's box.
    TagField,
    /// A row of chips, each this many ch wide.
    Chips(Vec<u8>),
    /// The land target's stepper: minus, the count, plus.
    Stepper,
    /// The price box and its clear x, then its currency chips, each this many ch wide.
    Price(Vec<u8>),
}

/// A filled text box's ghost: the box, then its clear x's square.
#[component]
fn GhostInput() -> Element {
    rsx! {
        div { class: "input-clear-wrap has-text",
            div { class: "input skeleton-box" }
            span { class: "input-clear-btn ghost-box", "aria-hidden": "true" }
        }
    }
}

/// Chips `chars` ch wide each.
#[component]
fn GhostChips(chips: Vec<u8>) -> Element {
    rsx! {
        for (i, ch) in chips.into_iter().enumerate() {
            span { key: "{i}", class: "skeleton-bar tag-chip-ghost", style: "width: {ch}ch;" }
        }
    }
}

/// One ghost field: a label row with a bar `label` ch wide and its `?`, then what it holds.
#[component]
fn GhostField(label: u8, ghost: Ghost) -> Element {
    rsx! {
        div { class: "form-field",
            div { class: "label-row",
                span { class: "skeleton-bar", style: "width: {label}ch;" }
                span { class: "info-button ghost-box" }
            }
            match ghost {
                Ghost::Field => rsx! { GhostInput {} },
                Ghost::TagField => rsx! { div { class: "tag-field skeleton-box" } },
                Ghost::Chips(chips) => rsx! {
                    div { class: "option-row", GhostChips { chips } }
                },
                Ghost::Stepper => rsx! {
                    div { class: "stepper",
                        span { class: "stepper-btn ghost-box" }
                        span { class: "land-value",
                            span { class: "skeleton-bar ghost-text", style: "width: 2ch;" }
                        }
                        span { class: "stepper-btn ghost-box" }
                    }
                },
                Ghost::Price(chips) => rsx! {
                    div { class: "price-row",
                        GhostInput {}
                        GhostChips { chips }
                    }
                },
            }
        }
    }
}

/// One ghost section: a heading `heading` ch wide, on the line its h2 takes, over its `children`.
#[component]
fn GhostSection(heading: u8, children: Element) -> Element {
    rsx! {
        section { class: "form-section",
            div { class: "form-section-ghost",
                span { class: "skeleton-bar", style: "width: {heading}ch;" }
            }
            {children}
        }
    }
}

/// The form's three sections as shapes, the command zone's field among them, so the form lands
/// on them without moving.
#[component]
pub fn DeckFormSkeleton() -> Element {
    rsx! {
        div { class: "deck-form", "aria-busy": "true",
            GhostSection { heading: 7,
                GhostField { label: 9, ghost: Ghost::Field }
                GhostField { label: 6, ghost: Ghost::Field }
                GhostField { label: 9, ghost: Ghost::Field }
                GhostField { label: 11, ghost: Ghost::Chips(vec![14, 8, 12, 13, 8]) }
            }
            GhostSection { heading: 4,
                GhostField { label: 9, ghost: Ghost::TagField }
                GhostField { label: 11, ghost: Ghost::TagField }
                GhostField { label: 10, ghost: Ghost::Chips(vec![9, 7, 7, 9, 17]) }
            }
            GhostSection { heading: 6,
                GhostField { label: 11, ghost: Ghost::Stepper }
                GhostField { label: 12, ghost: Ghost::Price(vec![4, 4, 4]) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skeleton_is_shapes_only() {
        let mut dom = VirtualDom::new(DeckFormSkeleton);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        let text: String = html
            .split('<')
            .filter_map(|tag| tag.split_once('>').map(|(_, text)| text))
            .collect();
        assert!(text.trim().is_empty(), "no words: {text}");
        assert!(!html.contains("<h2") && !html.contains("<label"), "{html}");
        assert_eq!(
            html.matches(r#"class="input skeleton-box""#).count(),
            4,
            "{html}"
        );
    }
}
