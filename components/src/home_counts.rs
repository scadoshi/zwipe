//! Home's counts group: a small heading row (the Activity link, then the You | All pair that
//! switches between the user's own counts and everybody's) over three big numbers on the page,
//! unboxed. A switch rolls the numbers to the other counts. The heading row shares its look with
//! the colors bar's through `.home-group-head`; the rest is the `.home-counts` rules in
//! `magic.css`.

use dioxus::prelude::*;
use orangui::{Chip, StatsStrip};
use zwipe_ui::home::{Figures, Scope};
use zwipe_ui::screens::home::{self, Destination};

/// The scopes in the pair's order.
const SCOPES: [Scope; 2] = [Scope::OnlyMe, Scope::Everybody];

/// The counts group for `figures` under `scope`, each figure rolling until it arrives. Picking
/// the other scope calls `on_scope` with it. The heading links to Activity through `href` and
/// `on_go`.
#[component]
pub fn HomeCounts(
    figures: Figures,
    scope: Scope,
    href: Callback<Destination, String>,
    on_go: EventHandler<Destination>,
    on_scope: EventHandler<Scope>,
) -> Element {
    let figures: Vec<(Option<u64>, &'static str)> =
        figures.values().into_iter().zip(Figures::LABELS).collect();
    rsx! {
        div { class: "home-counts",
            div { class: "home-group-head",
                h2 {
                    a {
                        class: "home-section-title-link",
                        href: href.call(Destination::Activity),
                        onclick: move |e: MouseEvent| {
                            e.prevent_default();
                            on_go.call(Destination::Activity);
                        },
                        {home::ACTIVITY}
                    }
                }
                div { class: "home-scope", role: "group", "aria-label": home::WHOSE_COUNTS,
                    for option in SCOPES {
                        Chip {
                            key: "{option.choice()}",
                            selected: option == scope,
                            onclick: move |_| {
                                if option != scope {
                                    on_scope.call(option);
                                }
                            },
                            {option.choice()}
                        }
                    }
                }
            }
            // Keyed by scope, so a switch mounts the strip afresh and its figures roll.
            for shown in [scope] {
                StatsStrip { key: "{shown.choice()}", figures: figures.clone(), compact: true }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(scope: Scope) -> String {
        crate::test_render::render(move || {
            rsx! {
                HomeCounts {
                    figures: Figures::ZERO,
                    scope,
                    href: Callback::new(|d: Destination| format!("{d:?}")),
                    on_go: move |_| {},
                    on_scope: move |_| {},
                }
            }
        })
    }

    #[test]
    fn the_pair_fills_the_scope_showing() {
        let html = render(Scope::OnlyMe);
        assert!(html.contains(r#"class="chip selected">You<"#), "{html}");
        assert!(html.contains(r#"class="chip">All<"#), "{html}");
        for label in Figures::LABELS {
            assert!(html.contains(label), "{label}: {html}");
        }
    }

    #[test]
    fn the_heading_row_links_to_activity_with_the_pair_beside_it_over_the_counts() {
        let html = render(Scope::Everybody);
        let at = |needle: &str| {
            html.find(needle)
                .unwrap_or_else(|| panic!("{needle}: {html}"))
        };
        let row = at(r#"class="home-group-head""#);
        let link = at(r#"href="Activity""#);
        let pair = at(r#"role="group""#);
        let figures = at(r#"class="stats-figures""#);
        assert!(row < link && link < pair && pair < figures, "{html}");
        assert!(html.contains(">Activity</a>"), "{html}");
        assert!(html.contains(r#"aria-label="Whose counts""#), "{html}");
        assert!(!html.contains("stats-source"), "{html}");
    }
}
