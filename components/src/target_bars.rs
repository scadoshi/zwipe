//! The deck page's Targets panel: a row per card target, its name, a bar and the count against the target. The rows are the `chart-rows` every horizontal chart draws; the fill's color says short, hit or over.

use dioxus::prelude::*;
use zwipe_ui::deck::form::CardTarget;
use zwipe_ui::deck::targets::{Standing, TargetBar};

use crate::GhostText;
use crate::icons::EditIcon;

/// The Targets panel's title, on the Profile's fold and over the bars wherever else they stand.
pub(crate) const TITLE: &str = "Targets";

/// What the Targets panel draws on a page of stats.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Targets {
    /// No panel, as on a shared deck, which knows only its land target; Mana counts the lands.
    #[default]
    Hidden,
    /// The panel's ghost: the owner's deck is on its way.
    Loading,
    /// A row per target.
    Loaded(Vec<TargetBar>),
}

/// The fill of a bar at `standing`: aqua on the way, green at the target, yellow past it, none with no target.
fn fill(standing: Option<Standing>) -> &'static str {
    match standing {
        Some(Standing::Short) => "var(--color-progress)",
        Some(Standing::Hit) => "var(--color-success)",
        Some(Standing::Over) => "var(--color-warning)",
        None => "transparent",
    }
}

/// The panel's rows. One with no target keeps its track with nothing in it, and a plain count.
#[component]
pub(crate) fn TargetBars(bars: Vec<TargetBar>) -> Element {
    rsx! {
        div { class: "deck-stat-body",
            div { class: "color-bars target-bars chart-rows",
                for (index, bar) in bars.into_iter().enumerate() {
                    div { key: "{bar.target.name()}", class: "chart-row",
                        span { class: "chart-row-label", {bar.target.name()} }
                        div { class: "chart-track",
                            div {
                                class: if bar.pct() > 0 { "color-bar-fill chart-bar" } else { "color-bar-fill chart-bar empty" },
                                style: "width: {bar.pct()}%; background-color: {fill(bar.standing())}; {crate::charts::bar_delay(index)}",
                            }
                        }
                        span { class: "chart-row-count",
                            "{bar.count}"
                            if let Some(goal) = bar.goal {
                                span { class: "text-muted", "/{goal}" }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// [`TargetBars`] while the deck loads: a row per target, as tall as the loaded one.
#[component]
pub(crate) fn TargetBarsGhost() -> Element {
    rsx! {
        div { class: "deck-stat-body",
            div { class: "color-bars target-bars chart-rows",
                for target in CardTarget::ALL {
                    div { key: "{target.name()}", class: "chart-row",
                        span { class: "chart-row-label", GhostText { chars: u16::try_from(target.name().len()).unwrap_or(5) } }
                        div { class: "skeleton-bar chart-track" }
                        span { class: "chart-row-count", GhostText { chars: 5 } }
                    }
                }
            }
        }
    }
}

/// The pencil beside the panel's title, which opens the Card targets drawer.
#[component]
pub(crate) fn EditTargetsButton(onclick: EventHandler<()>) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: "btn-action btn-icon heading-edit",
            "aria-label": "Edit card targets",
            onclick: move |_| onclick.call(()),
            EditIcon {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(bars: Vec<TargetBar>) -> String {
        let mut dom = VirtualDom::new_with_props(TargetBars, TargetBarsProps { bars });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn bar(count: usize, goal: Option<usize>) -> TargetBar {
        TargetBar {
            target: CardTarget::Lands,
            off: false,
            count,
            goal,
        }
    }

    #[test]
    fn a_row_is_the_charts_own_row_and_styles_nothing_itself() {
        let html = render(vec![bar(23, Some(37))]);
        for cell in [
            r#"<div class="chart-row">"#,
            r#"<span class="chart-row-label">Lands</span>"#,
            r#"<div class="chart-track">"#,
            r#"<span class="chart-row-count">23<span class="text-muted">/37</span></span>"#,
        ] {
            assert!(html.contains(cell), "no `{cell}`: {html}");
        }
        for own in ["font-size", "height", "gap", "padding"] {
            assert!(!html.contains(own), "a row sets its own `{own}`: {html}");
        }
    }

    #[test]
    fn a_bar_takes_its_color_from_where_the_count_stands() {
        for (count, width, color) in [
            (5, 50, "--color-progress"),
            (10, 100, "--color-success"),
            (12, 100, "--color-warning"),
        ] {
            let html = render(vec![bar(count, Some(10))]);
            let want = format!("width: {width}%; background-color: var({color});");
            assert!(html.contains(&want), "{want} in {html}");
            assert!(html.contains("/10"), "{html}");
        }
    }

    #[test]
    fn a_target_of_zero_fills_its_bar() {
        let html = render(vec![bar(0, Some(0))]);
        assert!(
            html.contains("width: 100%; background-color: var(--color-success);"),
            "{html}"
        );
        assert!(!html.contains("empty") && html.contains("/0"), "{html}");
    }

    #[test]
    fn a_target_that_is_off_keeps_its_track_empty_beside_a_plain_count() {
        let html = render(vec![TargetBar {
            off: true,
            ..bar(7, None)
        }]);
        assert!(html.contains("chart-track"), "{html}");
        assert!(
            html.contains("width: 0%; background-color: transparent;"),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="chart-row-count">7</span>"#),
            "{html}"
        );
    }

    #[test]
    fn a_row_with_no_target_matches_one_that_is_off() {
        let html = render(vec![bar(2, None)]);
        assert!(
            html.contains("chart-track") && html.contains("width: 0%;"),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="chart-row-count">2</span>"#),
            "{html}"
        );
    }
}
