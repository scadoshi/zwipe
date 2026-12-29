//! The header's rule as a run's progress bar.

use dioxus::prelude::*;
use zwipe_ui::screens::tune_cuts::Step;

/// The steps of the run on screen, which the screen sets and clears and the header draws:
/// `None` leaves the header its plain rule.
pub static RUN_STEPS: GlobalSignal<Option<[Step; 3]>> = Signal::global(|| None);

/// The header's bottom rule while a run is going, drawn inside the header's own box from
/// [`RUN_STEPS`]: three steps in the rule's place, each filling in the accent while it runs and
/// turning the success color once it is finished. The header hides its own rule while this is
/// there, so one line shows. With every step done the fills fade to the rule's color and the
/// header's rule comes back. Draws nothing with no run.
#[component]
pub fn ProgressRule() -> Element {
    let Some(steps) = RUN_STEPS() else {
        return rsx! {};
    };
    let done = steps.iter().all(|step| step.done);
    rsx! {
        div {
            class: if done { "progress-rule progress-rule-done" } else { "progress-rule" },
            role: "progressbar",
            "aria-label": "Run progress",
            for (index, step) in steps.into_iter().enumerate() {
                span { key: "{index}", class: "progress-step",
                    span {
                        class: if step.done { "progress-fill progress-fill-done" } else { "progress-fill" },
                        style: "width: {step.percent}%;",
                    }
                }
            }
        }
    }
}
