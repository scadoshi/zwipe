//! Home's counts line: three big numbers on the page, unboxed, then the You | All pair that
//! switches between the user's own counts and everybody's. A switch rolls the numbers to the
//! other counts. The look is the `.home-counts` rules in `magic.css`.

use dioxus::prelude::*;
use orangui::{Chip, StatsStrip};
use zwipe_ui::home::{Figures, Scope};
use zwipe_ui::screens::home::WHOSE_COUNTS;

/// The scopes in the pair's order.
const SCOPES: [Scope; 2] = [Scope::OnlyMe, Scope::Everybody];

/// The counts line for `figures` under `scope`, each figure rolling until it arrives. Picking the
/// other scope calls `on_scope` with it.
#[component]
pub fn HomeCounts(figures: Figures, scope: Scope, on_scope: EventHandler<Scope>) -> Element {
    let figures: Vec<(Option<u64>, &'static str)> =
        figures.values().into_iter().zip(Figures::LABELS).collect();
    rsx! {
        div { class: "home-counts",
            // Keyed by scope, so a switch mounts the strip afresh and its figures roll.
            for shown in [scope] {
                StatsStrip {
                    key: "{shown.choice()}",
                    figures: figures.clone(),
                    compact: true,
                    source: rsx! {
                        div { class: "home-scope", role: "group", "aria-label": WHOSE_COUNTS,
                            for option in SCOPES {
                                Chip {
                                    key: "{option.choice()}",
                                    selected: option == shown,
                                    onclick: move |_| {
                                        if option != shown {
                                            on_scope.call(option);
                                        }
                                    },
                                    {option.choice()}
                                }
                            }
                        }
                    },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pair_fills_the_scope_showing() {
        let html = dioxus_ssr::render_element(rsx! {
            HomeCounts { figures: Figures::ZERO, scope: Scope::OnlyMe, on_scope: move |_| {} }
        });
        assert!(html.contains(r#"class="chip selected">You<"#), "{html}");
        assert!(html.contains(r#"class="chip">All<"#), "{html}");
        for label in Figures::LABELS {
            assert!(html.contains(label), "{label}: {html}");
        }
    }
}
