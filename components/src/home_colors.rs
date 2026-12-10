//! Home's Playstyle colors bar: one slim bar split into a segment per color the user's decks
//! hold, each segment's pip centered in it and its share under it, under the Playstyle heading
//! and a line naming the top two colors. A segment too narrow for its pip and share shows them
//! under a mouse. The look is the `.home-colors*` rules in `magic.css`.

use dioxus::prelude::*;
use orangui::InfoButton;
use zwipe_ui::colors::Share;
use zwipe_ui::screens::home::{self, Destination, PlayStyle};

use crate::LoadFailed;
use crate::color_bars::{COLORLESS_FILL, mana_var};

/// The share, in percent, under which a segment hides its pip and share until hovered.
const NARROW_SHARE_PCT: u32 = 8;

/// The colors bar for `play_style`: the bar, its ghost while the summary loads, a line before any
/// deck has a card, or the failure with `on_retry`. The heading links to Playstyle through `href`
/// and `on_go`; its "?" calls `on_info`.
#[component]
pub fn HomeColors(
    play_style: PlayStyle,
    href: Callback<Destination, String>,
    on_go: EventHandler<Destination>,
    on_info: EventHandler,
    on_retry: EventHandler,
) -> Element {
    rsx! {
        section { class: "home-colors",
            div { class: "home-section-head",
                h2 {
                    a {
                        class: "home-section-title-link",
                        href: href.call(Destination::Playstyle),
                        onclick: move |e: MouseEvent| {
                            e.prevent_default();
                            on_go.call(Destination::Playstyle);
                        },
                        {home::PLAYSTYLE}
                    }
                }
                InfoButton { onclick: move |_| on_info.call(()) }
            }
            match play_style {
                PlayStyle::Colors { shares, mostly } => rsx! {
                    if let Some(mostly) = mostly {
                        p { class: "home-colors-mostly", {mostly} }
                    }
                    ColorsBar { shares }
                },
                PlayStyle::Loading => rsx! {
                    div { class: "home-colors-ghost", "aria-hidden": "true",
                        span { class: "skeleton-bar ghost-text home-colors-mostly-ghost" }
                        span { class: "skeleton-bar home-colors-bar-ghost" }
                    }
                },
                PlayStyle::Empty => rsx! {
                    ColorsEmpty {}
                },
                PlayStyle::Failed => rsx! {
                    LoadFailed { message: home::PLAY_STYLE_FAILED, on_retry, class: "home-section-line" }
                },
            }
        }
    }
}

/// The bar: a segment per share, as wide as its count, filled in its color with the pip in it
/// and the share under it.
#[component]
fn ColorsBar(shares: Vec<Share>) -> Element {
    rsx! {
        div { class: "home-colors-bar",
            for share in shares {
                {
                    let (pip, fill) = match share.color {
                        Some(color) => (
                            color.to_short_name().to_lowercase(),
                            format!("var({})", mana_var(color)),
                        ),
                        None => ("c".to_owned(), COLORLESS_FILL.to_owned()),
                    };
                    let class = if share.pct < NARROW_SHARE_PCT {
                        "home-colors-seg narrow"
                    } else {
                        "home-colors-seg"
                    };
                    rsx! {
                        div { key: "{pip}", class, style: "--share: {share.count}; --fill: {fill};",
                            span { class: "home-colors-fill",
                                i { class: "ms ms-{pip} ms-cost" }
                            }
                            span { class: "home-colors-pct", "{share.pct}%" }
                        }
                    }
                }
            }
        }
    }
}

/// What the colors show in their place before any deck has a card, on Home and in Playstyle's
/// Colors section.
#[component]
pub fn ColorsEmpty() -> Element {
    rsx! {
        div { class: "message-empty home-colors-line", {home::NO_PLAY_STYLE} }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_ui::colors::ColorCounts;

    use super::*;

    #[test]
    fn each_color_is_a_segment_with_its_pip_and_share() {
        let counts = ColorCounts {
            cards: [6, 0, 0, 0, 13],
            colorless: 1,
        };
        let html = dioxus_ssr::render_element(rsx! {
            HomeColors {
                play_style: PlayStyle::Colors { shares: counts.shares(), mostly: counts.mostly() },
                href: Callback::new(|d: Destination| format!("{d:?}")),
                on_go: move |_| {},
                on_info: move |()| {},
                on_retry: move |()| {},
            }
        });
        assert_eq!(html.matches("class=\"home-colors-seg").count(), 3, "{html}");
        assert!(html.contains("Mostly green and white"), "{html}");
        assert!(
            html.contains("home-colors-seg narrow"),
            "colorless at 5%: {html}"
        );
        assert!(html.contains(r#"href="Playstyle""#), "{html}");
    }
}
