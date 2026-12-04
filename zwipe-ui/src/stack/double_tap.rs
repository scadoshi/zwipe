//! A double tap on a swipe stack's top card, which lifts the card to look at.
//!
//! A tap is a press released within [`TAP_SLOP_PX`] of where it started, so a tap never moves the
//! card far enough to swipe it, and a press that travels further is a drag, never a tap. Two taps
//! within [`DOUBLE_TAP_MS`] of each other and [`DOUBLE_TAP_PX`] apart make a double tap. A single
//! tap on a swipe card does nothing, so nothing waits to see whether a second tap follows. A
//! phone's webview follows a touch with mouse events of its own; a mouse release within
//! [`TOUCH_SHADOW_MS`] of a touch release is that echo, and counts for nothing.

use chrono::{DateTime, Utc};

/// How far, in CSS pixels, a press may move before it is a drag rather than a tap.
pub const TAP_SLOP_PX: f64 = 10.0;

/// The longest gap, in milliseconds, between the two taps of a double tap.
pub const DOUBLE_TAP_MS: i64 = 300;

/// How far apart, in CSS pixels, the two taps of a double tap may land.
pub const DOUBLE_TAP_PX: f64 = 32.0;

/// How long, in milliseconds, after a touch is released its echoed mouse release can arrive.
pub const TOUCH_SHADOW_MS: i64 = 800;

/// What made a press: a finger, or a mouse (or a webview's echo of a finger).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pointer {
    /// A touch screen.
    Touch,
    /// A mouse, a pen through mouse events, or a touch's echo.
    Mouse,
}

/// The taps on one stack so far, which [`DoubleTap::release`] reads and updates.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DoubleTap {
    /// When and where the last tap landed, while a second could still pair with it.
    last: Option<(DateTime<Utc>, (f64, f64))>,
    /// When the last touch was released, which mouse releases soon after echo.
    touched: Option<DateTime<Utc>>,
}

impl DoubleTap {
    /// No taps yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A press by `pointer` that started at `start` and was released at `end`, at `now`. Returns
    /// whether it completes a double tap, which then starts over, so a third tap begins a new
    /// pair. A press that moved past [`TAP_SLOP_PX`] forgets an earlier tap.
    pub fn release(
        &mut self,
        pointer: Pointer,
        start: (f64, f64),
        end: (f64, f64),
        now: DateTime<Utc>,
    ) -> bool {
        match pointer {
            Pointer::Touch => self.touched = Some(now),
            Pointer::Mouse => {
                if self.touched.is_some_and(|at| {
                    now.signed_duration_since(at).num_milliseconds() <= TOUCH_SHADOW_MS
                }) {
                    return false;
                }
            }
        }
        if distance(start, end) > TAP_SLOP_PX {
            self.last = None;
            return false;
        }
        let pairs = self.last.is_some_and(|(at, landed)| {
            now.signed_duration_since(at).num_milliseconds() <= DOUBLE_TAP_MS
                && distance(landed, end) <= DOUBLE_TAP_PX
        });
        self.last = if pairs { None } else { Some((now, end)) };
        pairs
    }
}

/// The straight-line distance between `a` and `b`.
fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (b.0 - a.0).hypot(b.1 - a.1)
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone};

    use super::*;

    fn at(ms: i64) -> DateTime<Utc> {
        Utc.timestamp_millis_opt(1_800_000_000_000)
            .unwrap()
            .checked_add_signed(Duration::milliseconds(ms))
            .unwrap()
    }

    fn tap(taps: &mut DoubleTap, pointer: Pointer, ms: i64, x: f64) -> bool {
        taps.release(pointer, (x, 100.0), (x, 100.0), at(ms))
    }

    #[test]
    fn two_quick_taps_in_one_place_are_a_double_tap() {
        let mut taps = DoubleTap::new();
        assert!(
            !tap(&mut taps, Pointer::Mouse, 0, 50.0),
            "one tap is nothing yet"
        );
        assert!(tap(&mut taps, Pointer::Mouse, 250, 60.0));
    }

    #[test]
    fn taps_too_far_apart_in_time_or_space_are_two_single_taps() {
        let mut taps = DoubleTap::new();
        tap(&mut taps, Pointer::Mouse, 0, 50.0);
        assert!(!tap(&mut taps, Pointer::Mouse, 400, 50.0), "too slow");
        let mut taps = DoubleTap::new();
        tap(&mut taps, Pointer::Mouse, 0, 50.0);
        assert!(!tap(&mut taps, Pointer::Mouse, 100, 120.0), "too far");
    }

    #[test]
    fn a_press_that_moves_is_a_drag_and_forgets_the_tap_before_it() {
        let mut taps = DoubleTap::new();
        tap(&mut taps, Pointer::Touch, 0, 50.0);
        assert!(!taps.release(Pointer::Touch, (50.0, 100.0), (50.0, 140.0), at(100)));
        assert!(
            !tap(&mut taps, Pointer::Touch, 200, 50.0),
            "the drag broke the pair"
        );
    }

    #[test]
    fn a_third_tap_starts_a_new_pair() {
        let mut taps = DoubleTap::new();
        tap(&mut taps, Pointer::Touch, 0, 50.0);
        assert!(tap(&mut taps, Pointer::Touch, 150, 50.0));
        assert!(!tap(&mut taps, Pointer::Touch, 300, 50.0));
    }

    #[test]
    fn a_touch_s_echoed_mouse_release_is_not_a_second_tap() {
        let mut taps = DoubleTap::new();
        assert!(!tap(&mut taps, Pointer::Touch, 0, 50.0));
        assert!(
            !tap(&mut taps, Pointer::Mouse, 30, 50.0),
            "the echo of the same tap"
        );
        assert!(
            tap(&mut taps, Pointer::Touch, 200, 50.0),
            "the real second tap"
        );
    }
}
