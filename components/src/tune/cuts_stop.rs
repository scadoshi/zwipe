//! A stop of Cuts, in the card's place.

use dioxus::prelude::*;
use zwipe_ui::screens::tune_cuts::{self, Stopped};

use crate::tune::die::use_reset;

/// A stop in the card's place: `heading`, `line` under it when the stop has more to say, and
/// one button that calls `on_action`.
#[component]
pub fn CutsStop(
    heading: String,
    #[props(default)] line: Option<String>,
    action: &'static str,
    on_action: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "cuts-stop",
            h2 { "{heading}" }
            if let Some(line) = line {
                p { class: "cuts-stop-line", "{line}" }
            }
            button {
                r#type: "button",
                class: "btn",
                onclick: move |_| on_action.call(()),
                {action}
            }
        }
    }
}

/// The stop for a run that was never made: why, what that means for the player's runs, and a
/// Back that calls `on_back`. With the day's runs used it says when they come back on the
/// device's own clock, and holds that line's room until the device has told the time.
#[component]
pub fn CutsStopped(why: Stopped, on_back: EventHandler<()>) -> Element {
    let reset = use_reset();
    let line = why.note(reset().as_ref());
    let line = line.or_else(|| (why == Stopped::NoRunsLeft).then(|| "\u{a0}".to_owned()));
    rsx! {
        CutsStop { heading: why.line(), line, action: tune_cuts::BACK, on_action: on_back }
    }
}

/// The stop for a run the AI provider turned away: that Tune is down, that no run was used and
/// the deck is as it was, and a Done that calls `on_done`. No Retry, which would fail the same
/// way.
#[component]
pub fn CutsDown(on_done: EventHandler<()>) -> Element {
    rsx! {
        CutsStop {
            heading: tune_cuts::DOWN,
            line: tune_cuts::RUN_NOT_USED.to_owned(),
            action: tune_cuts::DONE,
            on_action: on_done,
        }
    }
}

/// The stop for a run that finished with nothing to cut: that line alone and a Done that calls
/// `on_done`. No Retry, which would be answered the same, and no word about runs.
#[component]
pub fn CutsNoCuts(on_done: EventHandler<()>) -> Element {
    rsx! {
        CutsStop { heading: tune_cuts::NO_CUTS, action: tune_cuts::DONE, on_action: on_done }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn a_run_the_provider_turned_away_ends_on_done_with_no_retry() {
        let html = html(|| rsx! { CutsDown { on_done: move |()| {} } });
        assert!(
            html.contains("<h2>Workshop is down right now</h2>"),
            "{html}"
        );
        let line = "This didn't use a run. Your deck is unchanged.";
        assert!(
            html.contains(&line.replace('\'', "&#39;")) || html.contains(line),
            "{html}"
        );
        assert!(html.contains(">Done</button>"), "{html}");
        assert!(!html.contains("Retry"), "{html}");
    }

    #[test]
    fn a_run_with_nothing_to_cut_ends_on_done_with_no_retry_and_no_word_about_runs() {
        let html = html(|| rsx! { CutsNoCuts { on_done: move |()| {} } });
        assert!(html.contains("<h2>Nothing to cut here</h2>"), "{html}");
        assert!(html.contains(">Done</button>"), "{html}");
        assert!(!html.contains("cuts-stop-line"), "{html}");
        for word in ["Retry", "Back", "run", "down"] {
            assert!(!html.contains(word), "{word}: {html}");
        }
    }

    #[test]
    fn each_stop_says_why_and_what_it_means_for_the_runs() {
        for (why, heading, line) in [
            (
                Stopped::Paused,
                "Workshop is paused for now",
                "Back next month",
            ),
            (
                Stopped::Down,
                "Workshop is down right now",
                "Your runs are kept",
            ),
        ] {
            #[component]
            fn Stop(why: Stopped) -> Element {
                rsx! { CutsStopped { why, on_back: move |()| {} } }
            }
            let mut dom = VirtualDom::new_with_props(Stop, StopProps { why });
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            assert!(html.contains(&format!("<h2>{heading}</h2>")), "{html}");
            assert!(
                html.contains(&format!(r#"<p class="cuts-stop-line">{line}</p>"#)),
                "{html}"
            );
            assert!(html.contains(">Back</button>"), "{html}");
            assert!(!heading.contains(','), "no header carries a comma");
        }
    }

    #[test]
    fn a_stop_with_nothing_more_to_say_has_no_second_line() {
        let html = html(|| rsx! { CutsStopped { why: Stopped::Off, on_back: move |()| {} } });
        assert!(html.contains("<h2>Workshop is off</h2>"), "{html}");
        assert!(!html.contains("cuts-stop-line"), "{html}");
    }
}
