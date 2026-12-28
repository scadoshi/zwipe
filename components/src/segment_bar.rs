//! One bar split into segments, each as wide as its share: Home's Playstyle colors, a deck's
//! Colors bars and its Types line. The `.home-colors-bar` and `.segments-inside` rules in
//! `magic.css` draw it.

use dioxus::prelude::*;

/// One segment of a [`SegmentBar`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Segment {
    /// The segment's key, unique in its bar.
    pub(crate) key: String,
    /// The classes of its symbol, such as `ms ms-w ms-cost`.
    pub(crate) glyph: String,
    /// Its fill as a CSS color.
    pub(crate) fill: String,
    /// Its share of the bar. A bar with its values inside keeps a segment of none at no width,
    /// so a share that falls to nothing or rises from it eases.
    pub(crate) weight: u32,
    /// What it reads, such as `23` or `43%`.
    pub(crate) value: String,
    /// What it stands for in words, such as `Red: 23 cards`.
    pub(crate) name: String,
}

/// Where a [`SegmentBar`] puts its values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Values {
    /// Under each segment. One too narrow for its symbol or its value shows them under a mouse.
    Under,
    /// Beside the symbol in each segment, which is never narrower than the two.
    Inside,
}

/// The bar. `label` names it to a screen reader.
#[component]
pub(crate) fn SegmentBar(
    segments: Vec<Segment>,
    values: Values,
    #[props(default)] label: Option<&'static str>,
) -> Element {
    match values {
        Values::Under => rsx! {
            div { class: "home-colors-bar",
                for Segment { key, glyph, fill, weight, value, .. } in segments {
                    div { key: "{key}", class: "home-colors-seg", style: "--share: {weight}; --fill: {fill};",
                        span { class: "home-colors-fill",
                            i { class: glyph }
                        }
                        span { class: "home-colors-pct", "{value}" }
                    }
                }
            }
        },
        Values::Inside => rsx! {
            div { class: "home-colors-bar segments-inside", role: "group", "aria-label": label,
                for Segment { key, glyph, fill, weight, value, name } in segments {
                    div {
                        key: "{key}",
                        class: if weight > 0 { "home-colors-seg" } else { "home-colors-seg empty" },
                        style: "--share: {weight}; --fill: {fill}; --chars: {value.chars().count()};",
                        role: "img",
                        "aria-label": name.clone(),
                        "aria-hidden": (weight == 0).then_some("true"),
                        title: name,
                        span { class: "home-colors-fill",
                            i { class: glyph }
                            span { "{value}" }
                        }
                    }
                }
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(key: &str, weight: u32) -> Segment {
        Segment {
            key: key.to_owned(),
            glyph: format!("ms ms-{key} ms-cost"),
            fill: "var(--mana-red)".to_owned(),
            weight,
            value: weight.to_string(),
            name: format!("Red: {weight} cards"),
        }
    }

    #[test]
    fn a_segment_says_what_it_is_and_one_of_nothing_holds_no_place() {
        let html = crate::test_render::render(|| {
            rsx! {
                SegmentBar {
                    segments: vec![segment("r", 23), segment("g", 0)],
                    values: Values::Inside,
                    label: "Cards",
                }
            }
        });
        assert!(html.contains(r#"aria-label="Red: 23 cards""#), "{html}");
        assert!(html.contains(r#"title="Red: 23 cards""#), "{html}");
        assert_eq!(html.matches("home-colors-seg empty").count(), 1, "{html}");
        assert_eq!(html.matches(r#"aria-hidden="true""#).count(), 1, "{html}");
    }
}
