//! Home's Playstyle colors bar, the end of Home's header line: a small heading row (the Playstyle
//! link, its "?" and a line naming the top two colors), then one slim bar split into a segment per
//! color the user's decks hold, each segment's pip centered in it and its share under it. A
//! segment too narrow for its pip and share shows them under a mouse. Every state fills the same
//! height, so the header line keeps its height when the summary arrives. The heading row shares
//! its look with the counts' through `.home-group-head`; the rest is the `.home-colors*` rules in
//! `magic.css`.

use dioxus::prelude::*;
use orangui::InfoButton;
use zwipe_ui::colors::Share;
use zwipe_ui::screens::home::{self, Destination, PlayStyle};

use crate::{LoadFailed, color_bars};

/// The share, in percent, under which a segment hides its pip and share until hovered.
const NARROW_SHARE_PCT: u32 = 8;

/// The colors bar for `play_style`: the bar, its ghost in the bar's shape while the summary
/// loads, a line before any deck has a card, or the failure with `on_retry`. The heading links to
/// Playstyle through `href` and `on_go`; its "?" calls `on_info`.
#[component]
pub fn HomeColors(
    play_style: PlayStyle,
    href: Callback<Destination, String>,
    on_go: EventHandler<Destination>,
    on_info: EventHandler,
    on_retry: EventHandler,
) -> Element {
    let mostly = match &play_style {
        PlayStyle::Colors { mostly, .. } => mostly.clone(),
        PlayStyle::Loading | PlayStyle::Empty | PlayStyle::Failed => None,
    };
    let loading = play_style == PlayStyle::Loading;
    rsx! {
        section { class: "home-colors",
            div { class: "home-group-head",
                // While the summary loads the heading and its "?" are ghosts in their own boxes.
                h2 {
                    if loading {
                        span { class: "ghost-box", "aria-hidden": "true", {home::PLAYSTYLE} }
                    } else {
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
                }
                if loading {
                    span { class: "info-button ghost-box", "aria-hidden": "true", "?" }
                } else {
                    InfoButton { onclick: move |_| on_info.call(()) }
                }
                if let Some(mostly) = mostly {
                    p { class: "home-colors-mostly", {mostly} }
                }
                if loading {
                    span {
                        class: "skeleton-bar ghost-text home-colors-mostly-ghost",
                        "aria-hidden": "true",
                    }
                }
            }
            div { class: "home-colors-body",
                match play_style {
                    PlayStyle::Colors { shares, .. } => rsx! {
                        ColorsBar { shares }
                    },
                    PlayStyle::Loading => rsx! {
                        span { class: "skeleton-bar home-colors-bar-ghost", "aria-hidden": "true" }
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
}

/// The bar: a segment per share, as wide as its count, filled in its color with the pip in it
/// and the share under it.
#[component]
fn ColorsBar(shares: Vec<Share>) -> Element {
    rsx! {
        div { class: "home-colors-bar",
            for share in shares {
                {
                    let (pip, fill) = color_bars::pip_and_fill(share.color);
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
        let html = crate::test_render::render(move || {
            rsx! {
                HomeColors {
                    play_style: PlayStyle::Colors { shares: counts.shares(), mostly: counts.mostly() },
                    href: Callback::new(|d: Destination| format!("{d:?}")),
                    on_go: move |_| {},
                    on_info: move |()| {},
                    on_retry: move |()| {},
                }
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

    #[test]
    fn the_loading_bar_ghosts_in_the_bars_place_with_no_words() {
        let html = crate::test_render::render(move || {
            rsx! {
                HomeColors {
                    play_style: PlayStyle::Loading,
                    href: Callback::new(|d: Destination| format!("{d:?}")),
                    on_go: move |_| {},
                    on_info: move |()| {},
                    on_retry: move |()| {},
                }
            }
        });
        let body = html
            .find("home-colors-body")
            .expect("the body holds the bar's place");
        let ghost = html.find("home-colors-bar-ghost").expect("the bar ghosts");
        assert!(body < ghost, "{html}");
        assert!(html.contains("home-colors-mostly-ghost"), "{html}");
        assert!(!html.contains("Mostly"), "{html}");
    }
}
