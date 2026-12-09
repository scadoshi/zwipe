//! Edit deck while the deck loads: the form's shape with no words in it.

use dioxus::prelude::*;

/// What a ghost field holds under its label bar.
#[derive(Debug, Clone, PartialEq)]
enum Ghost {
    /// A box shaped as this class.
    Box(&'static str),
    /// A row of chips, each this many ch wide.
    Chips(Vec<u8>),
}

/// One ghost field: a label bar `label` ch wide, then what it holds.
#[component]
fn GhostField(label: u8, ghost: Ghost) -> Element {
    rsx! {
        div { class: "form-field",
            div { class: "label-row",
                span { class: "skeleton-bar", style: "width: {label}ch;" }
            }
            match ghost {
                Ghost::Box(class) => rsx! { div { class: "{class} skeleton-box" } },
                Ghost::Chips(chips) => rsx! {
                    div { class: "option-row",
                        for (i, ch) in chips.into_iter().enumerate() {
                            span { key: "{i}", class: "skeleton-bar tag-chip-ghost", style: "width: {ch}ch;" }
                        }
                    }
                },
            }
        }
    }
}

/// One ghost section: a heading bar `heading` ch wide over its `children`.
#[component]
fn GhostSection(heading: u8, children: Element) -> Element {
    rsx! {
        section { class: "form-section",
            div { class: "skeleton-bar form-section-ghost", style: "width: {heading}ch;" }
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
                GhostField { label: 9, ghost: Ghost::Box("input") }
                GhostField { label: 6, ghost: Ghost::Box("input") }
                GhostField { label: 9, ghost: Ghost::Box("input") }
                GhostField { label: 11, ghost: Ghost::Chips(vec![14, 8, 12, 13, 8]) }
            }
            GhostSection { heading: 4,
                GhostField { label: 9, ghost: Ghost::Box("tag-field") }
                GhostField { label: 11, ghost: Ghost::Box("tag-field") }
                GhostField { label: 10, ghost: Ghost::Chips(vec![9, 7, 7, 9, 17]) }
            }
            GhostSection { heading: 6,
                GhostField { label: 11, ghost: Ghost::Chips(vec![4, 7, 4]) }
                GhostField { label: 12, ghost: Ghost::Box("input") }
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
