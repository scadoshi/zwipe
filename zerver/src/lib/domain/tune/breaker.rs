//! The switch that holds Tune back while the model's service is turning its calls away.

use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::time::Duration;

use chrono::{Datelike, NaiveDate};
use tokio::time::Instant;

/// How long Tune stays down after a refusal when no setting says otherwise.
pub const DEFAULT_WINDOW: Duration = Duration::from_secs(300);

/// Holds Tune down for a window after the model's service refuses a call for the account's own
/// standing: no credit, a bad key, no permission. Each further refusal starts the window again,
/// and once it has passed the next run asks the service as before.
///
/// It lives in this process's memory, so a restart forgets it and the next run finds out again.
#[derive(Debug)]
pub struct Breaker {
    /// What the marks below are counted from.
    started: Instant,
    /// How long one refusal holds Tune down.
    window: Duration,
    /// When Tune is down until, in milliseconds after `started`. Zero before any refusal.
    down_until_ms: AtomicU64,
    /// The last UTC day a refusal was the day's first, as days from the common era. Zero before
    /// any refusal.
    alerted_day: AtomicI32,
}

/// What one refusal did to the breaker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trip {
    /// Whether this is the first refusal of its UTC day, which is the one the operator hears of.
    pub first_today: bool,
}

impl Breaker {
    /// A breaker that holds Tune down for `window` after each refusal.
    #[must_use]
    pub fn new(window: Duration) -> Self {
        Self {
            started: Instant::now(),
            window,
            down_until_ms: AtomicU64::new(0),
            alerted_day: AtomicI32::new(0),
        }
    }

    /// How long one refusal holds Tune down.
    #[must_use]
    pub fn window(&self) -> Duration {
        self.window
    }

    /// Milliseconds from `started` to `at`, never zero.
    fn mark(&self, at: Instant) -> u64 {
        let millis = at.saturating_duration_since(self.started).as_millis();
        u64::try_from(millis).unwrap_or(u64::MAX).max(1)
    }

    /// Takes one refusal on the UTC day `today`: Tune is down for the window from now.
    pub fn trip(&self, today: NaiveDate) -> Trip {
        let until = self.mark(
            Instant::now()
                .checked_add(self.window)
                .unwrap_or_else(Instant::now),
        );
        self.down_until_ms.fetch_max(until, Ordering::Relaxed);
        let day = today.num_days_from_ce();
        Trip {
            first_today: self.alerted_day.swap(day, Ordering::Relaxed) != day,
        }
    }

    /// Whether a refusal's window is still running.
    #[must_use]
    pub fn is_down(&self) -> bool {
        self.mark(Instant::now()) < self.down_until_ms.load(Ordering::Relaxed)
    }
}

impl Default for Breaker {
    fn default() -> Self {
        Self::new(DEFAULT_WINDOW)
    }
}

#[cfg(test)]
mod tests {
    use tokio::time;

    use super::*;

    fn day(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn a_refusal_holds_tune_down_for_the_window_and_another_renews_it() {
        let breaker = Breaker::new(Duration::from_secs(300));
        assert!(!breaker.is_down(), "nothing refused yet");

        breaker.trip(day(29));
        assert!(breaker.is_down());
        time::advance(Duration::from_secs(200)).await;
        assert!(breaker.is_down());

        breaker.trip(day(29));
        time::advance(Duration::from_secs(200)).await;
        assert!(
            breaker.is_down(),
            "the second refusal started the window again"
        );
        time::advance(Duration::from_secs(101)).await;
        assert!(!breaker.is_down(), "the window has passed");
    }

    #[tokio::test(start_paused = true)]
    async fn only_the_first_refusal_of_a_day_is_the_days_first() {
        let breaker = Breaker::default();
        assert!(breaker.trip(day(29)).first_today);
        assert!(!breaker.trip(day(29)).first_today);
        assert!(breaker.trip(day(30)).first_today);
        assert!(!breaker.trip(day(30)).first_today);
    }
}
