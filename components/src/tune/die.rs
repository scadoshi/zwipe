//! The spindown d20 that counts a day's Tune runs, and the device's word on when they reset.

use dioxus::prelude::*;
use zwipe_ui::die::{self, Quat, TURN_MS, Turn};
use zwipe_ui::screens::tune_cuts::Reset;

/// The runs the die last settled on, kept for the app's life: the die opens on that face and
/// tips to today's number when it is next seen, so a run just used is a turn the player
/// watches. `None` until a die has been seen.
static SETTLED: GlobalSignal<Option<u32>> = Signal::global(|| None);

/// How long a turn waits before it starts, in milliseconds: the time a popout takes to open,
/// so the die tips once the player can see it.
const HOLD_MS: u32 = 240;

/// Sends how far a turn has come by the browser's clock, 0 to 1, once a frame from
/// [`HOLD_MS`] on until it is over. Under reduced motion it sends 1 at once, so the die is a
/// still on its new face.
fn turn_js() -> String {
    format!(
        "const t0 = performance.now() + {HOLD_MS}, still = matchMedia('(prefers-reduced-motion: reduce)').matches; \
         const tick = (now) => {{ const t = still ? 1 : Math.min(1, Math.max(0, (now - t0) / {TURN_MS})); \
         if (t > 0) dioxus.send(t); if (t < 1) requestAnimationFrame(tick); }}; requestAnimationFrame(tick);"
    )
}

/// Answers with when the next UTC day starts on the device's own clock: whether that is still
/// today there, and the time as the device writes it, in 12 or 24 hours as it is set.
const RESET_JS: &str = "const now = new Date(), next = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1)); \
     dioxus.send([next.toDateString() === now.toDateString(), next.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })]);";

/// When the day's runs come back, as the device tells the time. `None` until the device has
/// answered, and where there is no device to ask.
pub fn use_reset() -> ReadSignal<Option<Reset>> {
    let mut reset = use_signal(|| None);
    use_hook(move || {
        spawn(async move {
            let answer = document::eval(RESET_JS).recv::<(bool, String)>().await;
            if let Ok((same_day, time)) = answer {
                reset.set(Some(Reset { same_day, time }));
            }
        });
    });
    reset.into()
}

/// The die, 44px: `runs` on its front face, or blank with `None`, and faded when `dimmed`.
/// While `seen` it tips, one edge at a time by the shortest way, from the number it last
/// settled on to `runs`; out of sight it waits, so the turn plays where the player can watch.
/// A blank die stays on the face it had.
#[component]
pub fn Die(runs: Option<u32>, dimmed: bool, seen: bool) -> Element {
    let mut turn = use_signal(|| die::facing(SETTLED.peek().or(runs).unwrap_or(1)));
    let mut turning = use_signal(|| 0_u32);
    use_effect(use_reactive!(|(runs, seen)| {
        let (Some(runs), true) = (runs, seen) else {
            return;
        };
        if *SETTLED.peek() == Some(runs) {
            return;
        }
        *SETTLED.write() = Some(runs);
        let from: Quat = *turn.peek();
        let path = Turn::new(from, die::facing(runs));
        if !path.moves() {
            return;
        }
        let mine = turning.peek().wrapping_add(1);
        turning.set(mine);
        spawn(async move {
            let mut frames = document::eval(&turn_js());
            // A newer turn takes over from where this one stands.
            while *turning.peek() == mine {
                let Ok(progress) = frames.recv::<f64>().await else {
                    turn.set(path.at(1.0));
                    return;
                };
                turn.set(path.at(progress));
                if progress >= 1.0 {
                    return;
                }
            }
        });
    }));
    let drawing = die::draw(turn(), runs);
    let numeral = drawing.numeral.as_ref().map(|numeral| {
        let [a, b, c, d, e, f] = numeral.matrix;
        let matrix = format!("matrix({a:.3} {b:.3} {c:.3} {d:.3} {e:.3} {f:.3})");
        (numeral, matrix)
    });
    rsx! {
        span { class: if dimmed { "die die-dimmed" } else { "die" }, "aria-hidden": "true",
            svg { view_box: "0 0 {die::BOX} {die::BOX}",
                for (at, facet) in drawing.facets.iter().enumerate() {
                    polygon { key: "f{at}", points: "{facet.points}", fill_opacity: "{facet.shade:.3}" }
                }
                for (at, rim) in drawing.rim.iter().enumerate() {
                    line {
                        key: "r{at}",
                        x1: "{rim.from.0:.2}",
                        y1: "{rim.from.1:.2}",
                        x2: "{rim.to.0:.2}",
                        y2: "{rim.to.1:.2}",
                    }
                }
                if let Some((numeral, matrix)) = numeral {
                    text {
                        transform: "{matrix}",
                        x: "0",
                        y: "{numeral.baseline}",
                        font_size: "{numeral.size}",
                        text_decoration: if numeral.underlined { "underline" },
                        "{numeral.text}"
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(runs: Option<u32>, dimmed: bool) -> String {
        #[component]
        fn Page(runs: Option<u32>, dimmed: bool) -> Element {
            rsx! {
                Die { runs, dimmed, seen: true }
            }
        }
        let mut dom = VirtualDom::new_with_props(Page, PageProps { runs, dimmed });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_die_draws_its_faces_its_outline_and_the_runs_on_its_front() {
        let die = html(Some(3), false);
        assert_eq!(die.matches("<polygon").count(), 10, "{die}");
        assert_eq!(die.matches("<line").count(), 6, "{die}");
        assert!(die.contains(">3</text>"), "{die}");
        assert!(die.contains(r#"class="die""#), "{die}");
        assert!(die.contains(r#"aria-hidden="true""#), "{die}");
    }

    #[test]
    fn a_die_with_no_runs_is_blank_and_a_stopped_one_is_dimmed_with_its_number() {
        let blank = html(None, true);
        assert!(!blank.contains("<text"), "{blank}");
        assert!(blank.contains("die-dimmed"), "{blank}");
        let stopped = html(Some(2), true);
        assert!(stopped.contains(">2</text>"), "{stopped}");
        assert!(stopped.contains("die-dimmed"), "{stopped}");
    }
}
