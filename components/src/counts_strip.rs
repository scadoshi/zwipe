//! A row of counts over their labels, in [`crate::StatsStrip`]'s look, whose numbers ease from
//! the value they show to a new one instead of rolling random digits: a count already known when
//! it mounts sits still, one that arrives rises once from zero, and one that changes (You to
//! All) eases from the old value to the new. A count that has not arrived is a ghost bar.

use dioxus::prelude::*;
use orangui_core::number;

use crate::sleep::sleep_ms;

/// How long a count takes to ease to a new value, in milliseconds.
const EASE_MS: u32 = 600;

/// How often an easing count redraws, in milliseconds.
const FRAME_MS: u32 = 16;

/// The strip: each figure its value, `None` while it has not arrived, and its label. `compact`
/// prints `28.0k` rather than every digit. `source` is the chip row under it, if any.
#[component]
pub fn CountsStrip(
    figures: Vec<(Option<u64>, &'static str)>,
    #[props(default)] compact: bool,
    #[props(default)] source: Option<Element>,
) -> Element {
    rsx! {
        div { class: "stats-figures",
            section { class: "stats-strip",
                for (value, label) in figures {
                    div { key: "{label}", class: "stat",
                        span { class: "stat-num", EasedCount { value, compact } }
                        span { class: "stat-label",
                            if value.is_none() {
                                span { class: "ghost-box", "aria-hidden": "true", "{label}" }
                            } else {
                                "{label}"
                            }
                        }
                    }
                }
            }
            if let Some(source) = source {
                div { class: "stats-source", {source} }
            }
        }
    }
}

/// One count, easing to each new `value` from the one it shows (from zero the first time), or
/// a ghost bar while it has none. Under reduced motion it shows each value at once.
#[component]
fn EasedCount(value: Option<u64>, compact: bool) -> Element {
    let mut shown = use_signal(|| value);
    // Bumped by each new value, so an older ease stops drawing.
    let mut run = use_signal(|| 0u64);
    let reduced = crate::media::use_media("(prefers-reduced-motion: reduce)".to_owned());
    use_effect(use_reactive!(|value| {
        let Some(to) = value else {
            return;
        };
        let from = shown.peek().unwrap_or(0);
        if from == to {
            return;
        }
        let this = run.peek().wrapping_add(1);
        run.set(this);
        if *reduced.peek() {
            shown.set(Some(to));
            return;
        }
        spawn(async move {
            let frames = EASE_MS / FRAME_MS;
            for frame in 1..=frames {
                sleep_ms(FRAME_MS).await;
                if *run.peek() != this {
                    return;
                }
                shown.set(Some(eased(from, to, f64::from(frame) / f64::from(frames))));
            }
            shown.set(Some(to));
        });
    }));
    let print = if compact {
        number::short
    } else {
        number::with_separators
    };
    rsx! {
        match shown() {
            Some(count) => rsx! { "{print(count)}" },
            None => rsx! {
                span { class: "skeleton-bar ghost-text", style: "width: 4ch;" }
            },
        }
    }
}

/// The value `at` (0 to 1) of the way from `from` to `to`, on an ease-out curve, so it slows
/// as it lands and never passes `to`.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "counts stay far under 2^53, and the result lies between two u64s"
)]
fn eased(from: u64, to: u64, at: f64) -> u64 {
    let t = at.clamp(0.0, 1.0);
    let progress = 1.0 - (1.0 - t).powi(3);
    let start = from as f64;
    let value = start + (to as f64 - start) * progress;
    value.round().max(0.0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ease_starts_at_its_old_value_lands_on_its_new_and_never_passes_it() {
        assert_eq!(eased(12, 713, 0.0), 12);
        assert_eq!(eased(12, 713, 1.0), 713);
        let mut last = 12;
        for step in 1..=37 {
            let now = eased(12, 713, f64::from(step) / 37.0);
            assert!(now >= last && now <= 713, "step {step}: {now}");
            last = now;
        }
        let mut last = 713;
        for step in 1..=37 {
            let now = eased(713, 12, f64::from(step) / 37.0);
            assert!(now <= last && now >= 12, "down, step {step}: {now}");
            last = now;
        }
    }

    #[test]
    fn a_count_still_to_come_is_a_ghost_and_a_known_one_shows_at_once() {
        let html = crate::test_render::render(|| {
            rsx! {
                CountsStrip { figures: vec![(None, "Decks created"), (Some(1_842), "Searches run")] }
            }
        });
        assert!(html.contains("skeleton-bar ghost-text"), "{html}");
        assert!(html.contains("1,842"), "{html}");
        assert!(html.contains("Decks created"), "{html}");
    }
}
