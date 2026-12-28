//! Activity's header: the user's own counts as Home's counts line, unboxed, with a plain note under
//! it. Its look is the `.home-counts` rules in `magic.css`.

use dioxus::prelude::*;
use zwipe_ui::home::Scope;
use zwipe_ui::screens::home;

use crate::{CountsStrip, LoadFailed, StatsStripGhost};

/// The user's own counts as `figures`, noted `Only me`, or `Only me, live` once they are from this
/// launch. A ghost until `ready`, so they land with the rest of the screen. A host gives
/// `on_retry` only while the counts could not load with none to show: the failure and a Retry that
/// calls it then stand in the counts' place.
#[component]
pub fn MyCounts(
    figures: Vec<(Option<u64>, &'static str)>,
    live: bool,
    ready: bool,
    #[props(default)] on_retry: Option<EventHandler>,
) -> Element {
    rsx! {
        div { class: "home-counts",
            if !ready {
                StatsStripGhost {
                    labels: figures.iter().map(|(_, label)| *label).collect::<Vec<_>>(),
                    note: Scope::OnlyMe.source_note(/* live */ true),
                }
            } else if let Some(on_retry) = on_retry {
                LoadFailed { message: home::MY_COUNTS_FAILED, on_retry, class: "home-section-line" }
            } else {
                CountsStrip {
                    figures,
                    source: rsx! {
                        span { class: "stats-note", {Scope::OnlyMe.source_note(live)} }
                    },
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use zwipe_ui::home::Figures;

    use super::*;

    /// The header with no counts to show, `failed` or still loading.
    fn render(ready: bool, failed: bool) -> String {
        crate::test_render::render(move || {
            let figures: Vec<_> = Figures::default()
                .values()
                .into_iter()
                .zip(Figures::LABELS)
                .collect();
            let retry = EventHandler::new(|()| {});
            rsx! {
                MyCounts { figures, live: false, ready, on_retry: failed.then_some(retry) }
            }
        })
        .replace("&#39;", "'")
    }

    #[test]
    fn counts_that_failed_say_so_once_with_retry_and_show_no_figure() {
        let html = render(/* ready */ true, /* failed */ true);
        assert_eq!(html.matches(home::MY_COUNTS_FAILED).count(), 1, "{html}");
        assert_eq!(html.matches(">Retry<").count(), 1, "{html}");
        assert!(!html.contains("stats-figures"), "{html}");
        assert!(!html.contains("Only me"), "{html}");
    }

    #[test]
    fn counts_on_their_way_are_ghosts_with_no_failure() {
        let html = render(/* ready */ true, /* failed */ false);
        assert!(html.contains("ghost-box"), "{html}");
        assert!(!html.contains(">Retry<"), "{html}");
    }

    #[test]
    fn a_failure_waits_for_the_rest_of_the_screen() {
        let html = render(/* ready */ false, /* failed */ true);
        assert!(!html.contains(">Retry<"), "{html}");
    }
}
