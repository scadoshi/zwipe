//! Home's counts group: a small heading row (the Activity link, then the You | All pair that
//! switches between the user's own counts and everybody's) over three big numbers on the page,
//! unboxed. A switch eases the numbers to the other counts. The heading row shares its look with
//! the colors bar's through `.home-group-head`; the rest is the `.home-counts` rules in
//! `magic.css`.

use dioxus::prelude::*;
use orangui::Chip;
use zwipe_ui::home::{Figures, Scope};
use zwipe_ui::screens::home::{self, Destination};

use crate::pressable::follows_here;
use crate::{ChipGhost, LoadFailed};

/// The scopes in the pair's order.
const SCOPES: [Scope; 2] = [Scope::OnlyMe, Scope::Everybody];

/// The counts group for `figures` under `scope`, each figure a ghost until it arrives, and the
/// heading, the pair and the labels ghosts too until the first one does. `failed` is what stands
/// in the figures' place when they could not load, with a Retry that calls `on_retry`. Picking
/// the other scope calls `on_scope` with it. The heading links to Activity through `href` and
/// `on_go`.
#[component]
pub fn HomeCounts(
    figures: Figures,
    scope: Scope,
    href: Callback<Destination, String>,
    on_go: EventHandler<Destination>,
    on_scope: EventHandler<Scope>,
    #[props(default)] failed: Option<&'static str>,
    #[props(default)] on_retry: Option<EventHandler>,
) -> Element {
    let figures: Vec<(Option<u64>, &'static str)> =
        figures.values().into_iter().zip(Figures::LABELS).collect();
    // Before any count arrives the whole group is a ghost: heading, pair and labels.
    let loading = figures.iter().all(|(value, _)| value.is_none()) && failed.is_none();
    rsx! {
        div { class: "home-counts",
            div { class: "home-group-head",
                h2 {
                    if loading {
                        span { class: "ghost-box", "aria-hidden": "true", {home::ACTIVITY} }
                    } else {
                        a {
                            class: "home-section-title-link",
                            href: href.call(Destination::Activity),
                            onclick: move |e: MouseEvent| {
                                if follows_here(&e) {
                                    on_go.call(Destination::Activity);
                                }
                            },
                            {home::ACTIVITY}
                        }
                    }
                }
                div { class: "home-scope", role: "group", "aria-label": home::WHOSE_COUNTS,
                    for option in SCOPES {
                        if loading {
                            ChipGhost { key: "{option.choice()}", label: option.choice(), selected: option == scope }
                        } else {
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
            }
            if let Some(message) = failed {
                LoadFailed {
                    message,
                    on_retry: move |()| {
                        if let Some(on_retry) = on_retry {
                            on_retry.call(());
                        }
                    },
                    class: "home-section-line",
                }
            } else {
                crate::CountsStrip { figures }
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
    fn counts_that_failed_say_so_once_with_retry_and_show_no_figure() {
        let html = crate::test_render::render(|| {
            rsx! {
                HomeCounts {
                    figures: Figures::default(),
                    scope: Scope::OnlyMe,
                    href: Callback::new(|d: Destination| format!("{d:?}")),
                    on_go: move |_| {},
                    on_scope: move |_| {},
                    failed: Some(home::MY_COUNTS_FAILED),
                }
            }
        });
        assert_eq!(html.matches(">Retry<").count(), 1, "{html}");
        assert_eq!(html.matches("load your counts").count(), 1, "{html}");
        assert!(!html.contains("stats-figures"), "{html}");
        assert!(
            html.contains(r#"class="chip">All<"#),
            "All still opens: {html}"
        );
        assert!(html.contains(r#"href="Activity""#), "{html}");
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
