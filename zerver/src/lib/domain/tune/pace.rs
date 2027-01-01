//! How the free daily runs fall when spending runs ahead of the month, and who is told.
//!
//! Two lines are held at once, and the one further ahead sets the pace. The day's: a day's share
//! is what the month's cap had left when the UTC day began, over the days left in the month, that
//! day included. The month's: by the end of a day, an even month has spent that many days' worth
//! of its cap, and how far past that the month may be shrinks to nothing by its last day. So the
//! last day always has runs to give. [`Spend::pace`] holds the spend against both, and
//! [`Pace::runs`] is what a free account gets a day at that pace.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use chrono::{DateTime, Datelike, NaiveDate, Utc};

use crate::domain::email::models::SendEmail;
use crate::domain::tune::models::{Audience, Limits};
use crate::domain::tune::ports::{Operator, TuneRepository};

/// The day's shares a day may spend before free accounts drop to one run.
const SHARES_BEFORE_ONE_RUN: i128 = 2;

/// The day's shares a day may spend before free accounts get no runs.
const SHARES_BEFORE_NO_RUNS: i128 = 4;

/// How many even days' spend past its line the month may be before free accounts drop to one run.
/// Both this and [`MONTH_DAYS_BEFORE_NO_RUNS`] are for a month with every day still to come, and
/// shrink with the days that are left.
const MONTH_DAYS_BEFORE_ONE_RUN: i128 = 1;

/// How many even days' spend past its line the month may be before free accounts get no runs.
const MONTH_DAYS_BEFORE_NO_RUNS: i128 = 3;

/// What a run still at work counts as in the spend that limits the next one, in millionths of a
/// US dollar: a little over what a run costs, since its own cost is known only when it ends.
pub const RUN_AT_WORK_MICRO_USD: i64 = 60_000;

/// Millionths of a US dollar in a cent.
const MICRO_USD_A_CENT: i64 = 10_000;

/// What tells Tune the time. The server's is [`Utc::now`]; a test passes a fixed one.
pub type Clock = fn() -> DateTime<Utc>;

/// What every account's runs cost so far, as of one UTC day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spend {
    /// The day's cost, in millionths of a US dollar.
    pub day_micro_usd: i64,
    /// The month's cost, the day's included, in millionths of a US dollar.
    pub month_micro_usd: i64,
    /// Days left in the month, the day included.
    pub days_left: u32,
    /// Days in the month.
    pub days_in_month: u32,
}

impl Spend {
    /// How the spend stands against a `monthly_micro_usd` cap: the further ahead of the day's
    /// pace and the month's. A spend at exactly a limit has not passed it.
    #[must_use]
    pub fn pace(self, monthly_micro_usd: i64) -> Pace {
        self.day_pace(monthly_micro_usd)
            .max(self.month_pace(monthly_micro_usd))
    }

    /// How the day stands against its share of what the month had left.
    fn day_pace(self, monthly_micro_usd: i64) -> Pace {
        let day = i128::from(self.day_micro_usd);
        let before_today = i128::from(self.month_micro_usd).saturating_sub(day);
        let left = i128::from(monthly_micro_usd)
            .saturating_sub(before_today)
            .max(0);
        // Both sides times the days left, so a share is never rounded.
        let day = day.saturating_mul(i128::from(self.days_left));
        if day > left.saturating_mul(SHARES_BEFORE_NO_RUNS) {
            Pace::FarAhead
        } else if day > left.saturating_mul(SHARES_BEFORE_ONE_RUN) {
            Pace::Ahead
        } else {
            Pace::Even
        }
    }

    /// How the month stands against an even one at the end of the day.
    fn month_pace(self, monthly_micro_usd: i64) -> Pace {
        let cap = i128::from(monthly_micro_usd);
        let days = i128::from(self.days_in_month);
        let after_today = i128::from(self.days_left).saturating_sub(1);
        let so_far = days.saturating_sub(after_today);
        // Every side times the days in the month twice, so a share is never rounded.
        let past_the_line = i128::from(self.month_micro_usd)
            .saturating_mul(days)
            .saturating_mul(days)
            .saturating_sub(cap.saturating_mul(so_far).saturating_mul(days));
        let even_day = cap.saturating_mul(after_today);
        if past_the_line > even_day.saturating_mul(MONTH_DAYS_BEFORE_NO_RUNS) {
            Pace::FarAhead
        } else if past_the_line > even_day.saturating_mul(MONTH_DAYS_BEFORE_ONE_RUN) {
            Pace::Ahead
        } else {
            Pace::Even
        }
    }
}

/// How spending stands against the day's share and the month's line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pace {
    /// Within both first limits.
    Even,
    /// Past two of the day's shares, or the month's first limit.
    Ahead,
    /// Past four of the day's shares, or the month's last limit.
    FarAhead,
}

impl Pace {
    /// The runs a free account gets a day at this pace, out of `free` on an even one.
    #[must_use]
    pub fn runs(self, free: u32) -> u32 {
        match self {
            Self::Even => free,
            Self::Ahead => free.min(1),
            Self::FarAhead => 0,
        }
    }
}

/// The days left in `day`'s month, `day` included.
#[must_use]
pub fn days_left(day: NaiveDate) -> u32 {
    u32::from(day.num_days_in_month())
        .saturating_sub(day.day())
        .saturating_add(1)
}

/// What one UTC day's runs came to, for the owner's email.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayReport {
    /// What the runs cost.
    pub spend: Spend,
    /// How many accounts started a run that day.
    pub accounts: i64,
    /// How many of those accounts were made that day.
    pub new_accounts: i64,
}

/// The falls already told, so each is told once a UTC day.
///
/// It lives in this process's memory. [`Watch::note_start`] fills it in again after a restart.
#[derive(Debug, Default)]
struct Told(AtomicI64);

impl Told {
    /// Takes the fall to `pace` on `day`. True when nothing as far ahead was taken that day.
    fn is_first(&self, day: NaiveDate, pace: Pace) -> bool {
        let rank = match pace {
            Pace::Even => 0,
            Pace::Ahead => 1,
            Pace::FarAhead => 2,
        };
        // A later day outranks every pace of an earlier one.
        let mark = i64::from(day.num_days_from_ce())
            .saturating_mul(3)
            .saturating_add(rank);
        self.0.fetch_max(mark, Ordering::Relaxed) < mark
    }
}

/// Watches the day's spending and tells the owner when the free daily runs fall.
///
/// Nobody is told while Tune is open to granted accounts only, since no account is on the free
/// number then. Clones share what has been told.
#[derive(Debug, Clone)]
pub(crate) struct Watch {
    limits: Limits,
    audience: Audience,
    clock: Clock,
    owner: Option<Operator>,
    told: Arc<Told>,
}

impl Watch {
    /// A watch over `limits` for `audience`, on the system's clock, with nobody to mail.
    pub(crate) fn new(limits: Limits, audience: Audience) -> Self {
        Self {
            limits,
            audience,
            clock: Utc::now,
            owner: None,
            told: Arc::default(),
        }
    }

    /// The same watch mailing `owner`, or only logging with none.
    pub(crate) fn with_owner(self, owner: Option<Operator>) -> Self {
        Self { owner, ..self }
    }

    /// The same watch on `clock`.
    pub(crate) fn with_clock(self, clock: Clock) -> Self {
        Self { clock, ..self }
    }

    /// The time by the watch's clock.
    pub(crate) fn now(&self) -> DateTime<Utc> {
        (self.clock)()
    }

    /// Logs the first time today's free runs fall to one and to none, and mails the owner, when
    /// there is one. A failure to read the day or to send is logged and nothing more.
    pub(crate) async fn check<R: TuneRepository>(&self, repo: &R) {
        let Some((report, runs)) = self.fallen(repo).await else {
            return;
        };
        tracing::warn!(
            event = "tune_free_runs_fell",
            runs,
            day_micro_usd = report.spend.day_micro_usd,
            month_micro_usd = report.spend.month_micro_usd,
            accounts = report.accounts,
            new_accounts = report.new_accounts,
            "tune: spending ran ahead, free accounts get fewer runs today"
        );
        let Some(owner) = &self.owner else {
            return;
        };
        let email = email(&owner.address, report, runs, self.limits);
        if let Err(error) = owner.sender.send_email(email).await {
            tracing::error!("tune: the owner wasn't mailed that free runs fell: {error}");
        }
    }

    /// Takes a fall that came before this process started as told, so a restart mails nothing
    /// twice.
    pub(crate) async fn note_start<R: TuneRepository>(&self, repo: &R) {
        if let Some((_, runs)) = self.fallen(repo).await {
            tracing::warn!(
                event = "tune_free_runs_fell",
                runs,
                "tune: free accounts get fewer runs today, as before the start"
            );
        }
    }

    /// Today's report and the runs a free account gets, when that is a fall not taken yet.
    async fn fallen<R: TuneRepository>(&self, repo: &R) -> Option<(DayReport, u32)> {
        match self.audience {
            Audience::Granted => return None,
            Audience::Everyone => {}
        }
        let now = self.now();
        let report = match repo.fetch_day_report(now).await {
            Ok(report) => report,
            Err(error) => {
                tracing::error!("tune: the day's spending wasn't read: {error:#}");
                return None;
            }
        };
        let pace = report.spend.pace(self.limits.monthly_micro_usd);
        let runs = pace.runs(self.limits.daily_runs);
        let fell = runs < self.limits.daily_runs && self.told.is_first(now.date_naive(), pace);
        fell.then_some((report, runs))
    }
}

/// `micro_usd` as dollars and cents, rounded down to the cent.
fn dollars(micro_usd: i64) -> String {
    let cents = micro_usd.max(0) / MICRO_USD_A_CENT;
    format!("${}.{:02}", cents / 100, cents % 100)
}

/// The email telling the owner at `address` that free accounts get `runs` runs today.
fn email(address: &str, report: DayReport, runs: u32, limits: Limits) -> SendEmail {
    let (subject, now) = if runs == 0 {
        (
            "Workshop: no more free runs today",
            "Free accounts get no more runs until the next UTC day.",
        )
    } else {
        (
            "Workshop: free runs are down to 1 today",
            "Free accounts get 1 run each until the next UTC day.",
        )
    };
    let text = format!(
        "Workshop's spending ran ahead today. {now} Accounts with a grant keep their runs.\n\n\
         Spent today: {day}\n\
         Spent this month: {month} of {cap}\n\
         Accounts that ran it today: {accounts}\n\
         Of those, made today: {new_accounts}",
        day = dollars(report.spend.day_micro_usd),
        month = dollars(report.spend.month_micro_usd),
        cap = dollars(limits.monthly_micro_usd),
        accounts = report.accounts,
        new_accounts = report.new_accounts,
    );
    SendEmail {
        to: address.to_owned(),
        subject: subject.to_owned(),
        // Nothing in the text is markup: it is fixed words and numbers.
        html_body: format!("<pre>{text}</pre>"),
        text_body: Some(text),
        reply_to: None,
        from_name: None,
        headers: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tune::models::UsedSoFar;

    /// Five cents, in millionths of a US dollar.
    const RUN_COST: i64 = 50_000;

    fn date(month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2027, month, day).unwrap()
    }

    fn spend(day_micro_usd: i64, before_today: i64, on: NaiveDate) -> Spend {
        Spend {
            day_micro_usd,
            month_micro_usd: before_today.saturating_add(day_micro_usd),
            days_left: days_left(on),
            days_in_month: u32::from(on.num_days_in_month()),
        }
    }

    fn used(runs_today: u32, spend: Spend) -> UsedSoFar {
        UsedSoFar { runs_today, spend }
    }

    #[test]
    fn a_hundred_new_accounts_on_the_first_stop_just_past_the_months_line() {
        let limits = Limits::new(3, 50);
        let mut spent = 0;
        let mut runs = Vec::new();
        for _ in 0..100 {
            let mut ran = 0;
            for _ in 0..3 {
                let so_far = used(ran, spend(spent, 0, date(1, 1)));
                assert!(!so_far.paused(limits), "the cap is never what stops it");
                if so_far.runs_left(limits) == 0 {
                    break;
                }
                ran += 1;
                spent += RUN_COST;
            }
            runs.push(ran);
        }
        // An even day is $50 over 31 days. The month's last limit on the 1st is that and three
        // times 30/31 of it, $6.2955, just under the day's four shares.
        assert_eq!(
            spent, 6_300_000,
            "the first run past the month's line is the last"
        );
        assert_eq!(runs.iter().filter(|ran| **ran == 3).count(), 21);
        assert_eq!(runs.iter().filter(|ran| **ran == 0).count(), 16);
    }

    #[test]
    fn a_share_is_passed_only_by_more_than_it() {
        // $20 left of $31 over ten days: a share is two dollars, and the month is behind its line.
        for (day, pace) in [
            (0, Pace::Even),
            (4_000_000, Pace::Even),
            (4_000_001, Pace::Ahead),
            (8_000_000, Pace::Ahead),
            (8_000_001, Pace::FarAhead),
        ] {
            let spend = spend(day, 11_000_000, date(1, 22));
            assert_eq!(spend.pace(31_000_000), pace, "{day}");
        }
    }

    #[test]
    fn the_last_day_has_all_that_is_left_and_only_the_cap_stops_it() {
        assert_eq!(days_left(date(1, 31)), 1);
        assert_eq!(days_left(date(2, 28)), 1);
        assert_eq!(days_left(date(1, 1)), 31);
        assert_eq!(
            days_left(NaiveDate::from_ymd_opt(2028, 2, 1).unwrap()),
            29,
            "a leap year"
        );

        let limits = Limits::new(3, 50);
        let nearly = used(0, spend(9_950_000, 40_000_000, date(1, 31)));
        assert_eq!(nearly.runs_left(limits), 3);
        assert!(!nearly.paused(limits));
        let at_cap = used(0, spend(10_000_000, 40_000_000, date(1, 31)));
        assert!(at_cap.paused(limits), "the monthly pause still holds");
    }

    #[test]
    fn a_quiet_month_builds_a_bigger_share() {
        // $10 on the 22nd, ten days left. Unspent, a share is $5; with $30 gone it is $2.
        let limits = Limits::new(3, 50);
        let quiet = used(0, spend(10_000_000, 0, date(1, 22)));
        assert_eq!(quiet.runs_left(limits), 3, "two shares, not past them");
        let busy = used(0, spend(5_000_000, 30_000_000, date(1, 22)));
        assert_eq!(busy.runs_left(limits), 1, "two and a half shares");
    }

    /// Each day of a 31-day month under a $50 cap as its spend and the runs each account got,
    /// with `accounts` new accounts every day asking for three runs each, one after another.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "a test: small sums outside a #[test] fn"
    )]
    fn a_month_of(accounts: u32) -> Vec<(i64, Vec<u32>)> {
        let limits = Limits::new(3, 50);
        let mut before_today = 0;
        (1..=31)
            .map(|day| {
                let mut spent = 0;
                let mut runs = Vec::new();
                for _ in 0..accounts {
                    let mut ran = 0;
                    for _ in 0..3 {
                        let so_far = used(ran, spend(spent, before_today, date(1, day)));
                        if so_far.paused(limits) || so_far.runs_left(limits) == 0 {
                            break;
                        }
                        ran += 1;
                        spent += RUN_COST;
                    }
                    runs.push(ran);
                }
                before_today += spent;
                (spent, runs)
            })
            .collect()
    }

    #[test]
    fn a_hundred_new_accounts_every_day_leave_runs_on_every_day() {
        let month = a_month_of(100);
        for (day, (_, runs)) in (1..).zip(&month) {
            let given: u32 = runs.iter().sum();
            assert!(given >= 20, "day {day} gave {given} runs");
        }
        let total: i64 = month.iter().map(|(spent, _)| spent).sum();
        assert!(total <= 50_000_000, "{total} is past the cap");

        let (first, _) = month.first().unwrap();
        // 3.5 and 4.5 shares of $50 over 31 days.
        assert!((5_645_162..=7_258_064).contains(first), "{first} on day 1");
    }

    #[test]
    fn a_month_of_a_few_accounts_a_day_never_lowers_the_runs() {
        for (day, (_, runs)) in (1..).zip(a_month_of(10)) {
            assert!(runs.iter().all(|ran| *ran == 3), "day {day}: {runs:?}");
        }
    }

    #[test]
    fn the_months_line_is_passed_only_by_more_than_it() {
        // A $30 cap over April's 30 days: an even day is a dollar, and a day's share is no
        // limit here because the day itself spent nothing.
        for (day, month, pace) in [
            (15, 15_500_000, Pace::Even),
            (15, 15_500_001, Pace::Ahead),
            (15, 16_500_000, Pace::Ahead),
            (15, 16_500_001, Pace::FarAhead),
            (30, 30_000_000, Pace::Even),
            (30, 30_000_001, Pace::FarAhead),
        ] {
            let spend = spend(0, month, date(4, day));
            assert_eq!(spend.pace(30_000_000), pace, "{month} on day {day}");
        }
    }

    #[test]
    fn a_granted_account_keeps_its_number() {
        let far_ahead = used(1, spend(20_000_000, 0, date(1, 1)));
        let free = Limits::new(3, 50);
        assert_eq!(far_ahead.runs_left(free), 0);
        assert_eq!(far_ahead.runs_left(free.with_daily_runs(20)), 19);
        assert_eq!(
            far_ahead.runs_left(free.for_grant()),
            2,
            "a grant with no number of its own holds the free one"
        );
    }

    #[test]
    fn an_account_past_the_lowered_number_reads_none_left() {
        let limits = Limits::new(3, 50);
        let ahead = used(2, spend(4_000_000, 0, date(1, 1)));
        assert_eq!(ahead.runs_left(limits), 0);
        assert_eq!(
            ahead.runs_used(limits),
            1,
            "left and used are the runs a day"
        );
        let far_ahead = used(2, spend(7_000_000, 0, date(1, 1)));
        assert_eq!(far_ahead.runs_left(limits), 0);
        assert_eq!(far_ahead.runs_used(limits), 0);
    }

    #[test]
    fn a_free_number_of_one_or_none_never_rises() {
        assert_eq!(Pace::Ahead.runs(0), 0);
        assert_eq!(Pace::Ahead.runs(1), 1);
        assert_eq!(Pace::FarAhead.runs(1), 0);
    }

    #[test]
    fn a_fall_is_told_once_a_day() {
        let told = Told::default();
        assert!(told.is_first(date(1, 1), Pace::Ahead));
        assert!(!told.is_first(date(1, 1), Pace::Ahead));
        assert!(told.is_first(date(1, 1), Pace::FarAhead));
        assert!(!told.is_first(date(1, 1), Pace::Ahead), "it never climbs");
        assert!(told.is_first(date(1, 2), Pace::Ahead), "a new day");
        assert!(
            !told.is_first(date(1, 1), Pace::FarAhead),
            "a day gone by is not told"
        );
    }

    #[test]
    fn dollars_show_two_places() {
        assert_eq!(dollars(6_500_000), "$6.50");
        assert_eq!(dollars(50_000), "$0.05");
        assert_eq!(dollars(0), "$0.00");
    }
}
