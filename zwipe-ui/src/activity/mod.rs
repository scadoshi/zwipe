//! The Activity screen's math, ported from zwiper's `screens/activity/sections.rs`: the year's heatmap layout, its readout tags, the totals, the rate kinds and the role and tag tables' rows.

#[cfg(test)]
mod tests;

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use chrono::{Datelike, Duration, NaiveDate};
use orangui_core::{chart_math, number};
use zwipe_core::domain::card::{card_role, oracle_tag};
use zwipe_core::http::contracts::suggestions::{
    ACTIVITY_DAYS, HttpActivity, HttpActivityDay, HttpRoleRates, HttpSwipeOutcomes, HttpTagRates,
    PASS_BASELINE_WEIGHT,
};

use crate::tone::Tone;

/// A month label needs this many columns before the next one.
pub const LABEL_SPAN: usize = 3;

/// A day at or past this many times the median busy day is a peak.
const PEAK_RATIO: u32 = 4;

/// At most this many peaks, the biggest.
const MAX_PEAKS: usize = 12;

/// Rows in a heatmap column, one per weekday.
pub const DAYS_PER_WEEK: usize = 7;

/// Shades above empty, one per quarter of the busy days.
const SHADES: usize = 4;

/// A tag rate with no other players to go on: even odds.
const EVEN_ODDS: f64 = 0.5;

/// Card roles' line before any role has enough swipes to show.
pub const ROLES_EMPTY: &str = "Swipe more cards";

/// Oracle tags' line before any tag has enough swipes to show.
pub const TAGS_EMPTY: &str = "Swipe more cards";

/// Most skipped's line before any card qualifies.
pub const PASSES_EMPTY: &str = "None yet";

/// Oracle tags' line when no tag's share of any outcome beats other players'.
pub const NO_TAG_STANDS_OUT: &str = "No tags stand out from other players yet";

/// Rows on the Oracle tags table.
pub const TAG_ROWS: usize = 10;

/// The weekday labels down the heatmap's left, by row.
pub const WEEKDAY_LABELS: [(usize, &str); 3] = [(1, "Mon"), (3, "Wed"), (5, "Fri")];

/// One day on the heatmap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayCell {
    /// The week's column, oldest first.
    pub column: usize,
    /// The weekday's row, Sunday first.
    pub row: usize,
    /// The shade, 0 for no activity, then 1 to 4.
    pub level: u8,
    /// Whether the day is one of the year's peaks.
    pub peak: bool,
    /// The UTC date.
    pub date: NaiveDate,
    /// Swipes that day.
    pub swipes: u32,
    /// Searches that day.
    pub searches: u32,
}

/// The heatmap's days in place, its month labels as (column, name), and its width in columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeatLayout {
    /// Every day in place.
    pub cells: Vec<DayCell>,
    /// Each month label as its first column and short name.
    pub months: Vec<(usize, String)>,
    /// The grid's width in columns.
    pub columns: usize,
}

impl HeatLayout {
    /// The index of the cell at `column` and `row`, if that day is on the grid.
    #[must_use]
    pub fn index_at(&self, column: usize, row: usize) -> Option<usize> {
        self.cells
            .iter()
            .position(|c| c.column == column && c.row == row)
    }
}

/// One bar of a chart: Activity's four totals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bar {
    /// What a tap on the bar reports and reveals: the label, or a role or tag slug behind an abbreviated label.
    pub key: String,
    /// The bar's label.
    pub label: String,
    /// The figure beside the bar, shown when above 0.
    pub count: u64,
    /// The bar's length as a percentage of the chart's tallest bar, 0 to 100.
    pub pct: u32,
    /// Whether a chip chart draws its label as a tappable chip; false draws a gray chip that takes no tap.
    pub revealable: bool,
    /// The action color its column fills in; `None` fills in the text color.
    pub tone: Option<crate::tone::Tone>,
}

impl Bar {
    /// A bar whose key is its label, and which reveals.
    #[must_use]
    pub fn new(label: impl Into<String>, count: u64, pct: u32) -> Self {
        let label = label.into();
        Self {
            key: label.clone(),
            label,
            count,
            pct,
            revealable: true,
            tone: None,
        }
    }

    /// The same bar with a gray, untappable chip in a chip chart.
    #[must_use]
    pub fn with_no_reveal(self) -> Self {
        Self {
            revealable: false,
            ..self
        }
    }
}

/// A day's activity, the number its cell is shaded by.
fn activity_of(day: &HttpActivityDay) -> u32 {
    day.swipes.saturating_add(day.searches)
}

/// The shade for `count` given the busy days' counts sorted ascending: 0 for none, then 1 to 4 by which quarter of the busy days it falls in.
#[must_use]
pub fn level(count: u32, busy: &[u32]) -> u8 {
    if count == 0 || busy.is_empty() {
        return 0;
    }
    let quartile = |q: usize| {
        busy.get(busy.len().saturating_sub(1).saturating_mul(q) / SHADES)
            .copied()
            .unwrap_or(0)
    };
    if count <= quartile(1) {
        1
    } else if count <= quartile(2) {
        2
    } else if count <= quartile(3) {
        3
    } else {
        4
    }
}

/// Every day of the year ending `through`, laid out like GitHub's grid: columns are weeks starting on Sunday, rows are weekdays. A day missing from `days` is empty. A month is labeled at the first column whose Sunday falls in it, unless the next label lands within [`LABEL_SPAN`] columns, which leaves a partial first month unlabeled.
pub fn heat_layout(through: NaiveDate, days: &[HttpActivityDay]) -> HeatLayout {
    // A year reaching back past the first date has no grid to lay out.
    let Some((start, first_sunday)) = through
        .checked_sub_signed(Duration::days(ACTIVITY_DAYS.saturating_sub(1)))
        .and_then(|start| {
            let to_sunday = Duration::days(i64::from(start.weekday().num_days_from_sunday()));
            Some((start, start.checked_sub_signed(to_sunday)?))
        })
    else {
        return HeatLayout {
            cells: Vec::new(),
            months: Vec::new(),
            columns: 0,
        };
    };
    let by_day: HashMap<NaiveDate, &HttpActivityDay> = days.iter().map(|d| (d.day, d)).collect();
    let mut busy: Vec<u32> = days.iter().map(activity_of).filter(|&n| n > 0).collect();
    busy.sort_unstable();

    let mut cells = Vec::new();
    let mut months: Vec<(usize, String)> = Vec::new();
    let mut last_month = None;
    let mut date = start;
    while date <= through {
        let offset =
            usize::try_from(date.signed_duration_since(first_sunday).num_days()).unwrap_or(0);
        let (column, row) = (offset / DAYS_PER_WEEK, offset % DAYS_PER_WEEK);
        let (swipes, searches) = by_day.get(&date).map_or((0, 0), |d| (d.swipes, d.searches));
        if row == 0 && last_month != Some(date.month()) {
            if months
                .last()
                .is_some_and(|(previous, _)| column < previous.saturating_add(LABEL_SPAN))
            {
                months.pop();
            }
            months.push((column, date.format("%b").to_string()));
            last_month = Some(date.month());
        }
        cells.push(DayCell {
            column,
            row,
            level: level(swipes.saturating_add(searches), &busy),
            peak: false,
            date,
            swipes,
            searches,
        });
        let Some(next) = date.succ_opt() else {
            break;
        };
        date = next;
    }
    let counts: Vec<u32> = cells
        .iter()
        .map(|c| c.swipes.saturating_add(c.searches))
        .collect();
    for i in chart_math::peak_indices(&counts, PEAK_RATIO, MAX_PEAKS) {
        if let Some(cell) = cells.get_mut(i) {
            cell.peak = true;
        }
    }
    let columns = cells.last().map_or(0, |c| c.column.saturating_add(1));
    HeatLayout {
        cells,
        months,
        columns,
    }
}

/// `n` and its noun, singular for one, with thousands separators.
#[must_use]
pub fn counted(n: u32, one: &str, many: &str) -> String {
    let noun = if n == 1 { one } else { many };
    format!("{} {noun}", number::with_separators(u64::from(n)))
}

/// A picked day's tags: its swipes, its searches and its date.
#[must_use]
pub fn day_tags(cell: &DayCell) -> [String; 3] {
    [
        counted(cell.swipes, "swipe", "swipes"),
        counted(cell.searches, "search", "searches"),
        cell.date.format("%b %-d").to_string(),
    ]
}

/// The heatmap's resting tags, under the section's heading, which names the span: the year's swipes and searches.
pub fn year_tags(days: &[HttpActivityDay]) -> [String; 2] {
    let swipes = days
        .iter()
        .map(|d| d.swipes)
        .fold(0_u32, u32::saturating_add);
    let searches = days
        .iter()
        .map(|d| d.searches)
        .fold(0_u32, u32::saturating_add);
    [
        counted(swipes, "swipe", "swipes"),
        counted(searches, "search", "searches"),
    ]
}

/// The heatmap's year in words, its description for screen readers: "12 swipes and 3 searches in the last year".
#[must_use]
pub fn year_line(days: &[HttpActivityDay]) -> String {
    let [swipes, searches] = year_tags(days);
    format!("{swipes} and {searches} in the last year")
}

/// The four outcomes as Totals' parts: added, skipped, saved and removed, each against the largest.
#[must_use]
pub fn outcome_bars(outcomes: &HttpSwipeOutcomes) -> Vec<Bar> {
    let values = [
        ("Added", outcomes.added, Tone::Add),
        ("Skipped", outcomes.skipped, Tone::Pass),
        ("Maybeboard", outcomes.maybed, Tone::SetAside),
        ("Removed", outcomes.removed, Tone::Remove),
    ];
    let top = values.iter().map(|(_, n, _)| *n).max().unwrap_or(0).max(1);
    values
        .into_iter()
        .map(|(label, n, tone)| Bar {
            key: label.to_owned(),
            label: label.to_owned(),
            count: n,
            pct: n
                .saturating_mul(100)
                .checked_div(top)
                .and_then(|pct| u32::try_from(pct).ok())
                .unwrap_or(100),
            revealable: false,
            tone: Some(tone),
        })
        .collect()
}

/// Whether any swipe came to anything.
#[must_use]
pub fn has_outcomes(outcomes: &HttpSwipeOutcomes) -> bool {
    outcomes.added > 0 || outcomes.skipped > 0 || outcomes.maybed > 0 || outcomes.removed > 0
}

/// Orders Most skipped by the skips each row shows, most first. The server picks the cards by
/// how much more the user skips them than other players do; the list reads by its own count.
/// Ties keep the server's order.
pub fn order_passes(activity: &mut HttpActivity) {
    activity.passes.sort_by_key(|pass| Reverse(pass.skipped));
}

/// Whether the activity has anything to draw: a day, an outcome, a rate or a pass.
#[must_use]
pub fn has_anything(activity: &HttpActivity) -> bool {
    !activity.days.is_empty()
        || has_outcomes(&activity.outcomes)
        || !activity.roles.is_empty()
        || !activity.tags.is_empty()
        || !activity.passes.is_empty()
}

/// One outcome's share: three of the cards dealt, and Removed of the cards added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateKind {
    /// Added to a deck.
    Added,
    /// Skipped for a week.
    Skipped,
    /// Saved to a maybeboard.
    Maybed,
    /// Added and later taken out.
    Removed,
}

impl RateKind {
    /// Every kind, in the Totals bar's order.
    pub const ALL: [Self; 4] = [Self::Added, Self::Skipped, Self::Maybed, Self::Removed];

    /// The outcome's name, as Totals and the tables' keys name it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Added => "Added",
            Self::Skipped => "Skipped",
            Self::Maybed => "Maybeboard",
            Self::Removed => "Removed",
        }
    }

    /// The outcome counted and what it is a share of: the cards dealt, or for Removed the cards added.
    #[must_use]
    pub fn parts(self, outcomes: &HttpSwipeOutcomes) -> (u64, u64) {
        let dealt = outcomes
            .added
            .saturating_add(outcomes.skipped)
            .saturating_add(outcomes.maybed);
        match self {
            Self::Added => (outcomes.added, dealt),
            Self::Skipped => (outcomes.skipped, dealt),
            Self::Maybed => (outcomes.maybed, dealt),
            Self::Removed => (outcomes.removed.min(outcomes.added), outcomes.added),
        }
    }

    /// The share as a [`whole_percent`]; `None` with nothing to take a share of.
    #[must_use]
    pub fn percent(self, outcomes: &HttpSwipeOutcomes) -> Option<u32> {
        let (count, of) = self.parts(outcomes);
        whole_percent(count, of)
    }
}

/// `n` as a whole percent of `of`, rounded to the nearest (a half rounds up) and at most 100;
/// `None` when `of` is zero.
pub(crate) fn whole_percent(n: u64, of: u64) -> Option<u32> {
    let pct = n
        .min(of)
        .saturating_mul(100)
        .saturating_add(of / 2)
        .checked_div(of)?;
    Some(u32::try_from(pct).unwrap_or(100))
}

/// The cards dealt, split by what the user did with them: whole percents that sum to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    /// Added to a deck.
    pub added: u32,
    /// Skipped for a week.
    pub skipped: u32,
    /// Saved to a maybeboard.
    pub maybed: u32,
}

impl Split {
    /// The split of `outcomes`' dealt cards; `None` with none dealt. Each share rounds down and the percents left over go to the largest remainders, added first on a tie, so the three always fill the bar.
    #[must_use]
    pub fn of(outcomes: &HttpSwipeOutcomes) -> Option<Self> {
        let counts = [outcomes.added, outcomes.skipped, outcomes.maybed];
        let dealt = counts.iter().fold(0_u64, |sum, n| sum.saturating_add(*n));
        let mut shares: Vec<(u32, u64)> = Vec::with_capacity(counts.len());
        for count in counts {
            let scaled = count.saturating_mul(100);
            let whole = u32::try_from(scaled.checked_div(dealt)?).unwrap_or(100);
            shares.push((whole, scaled.checked_rem(dealt)?));
        }
        let whole = shares
            .iter()
            .fold(0_u32, |sum, (pct, _)| sum.saturating_add(*pct));
        let spare = usize::try_from(100_u32.saturating_sub(whole)).unwrap_or(0);
        let mut by_remainder: Vec<&mut (u32, u64)> = shares.iter_mut().collect();
        by_remainder.sort_by_key(|share| Reverse(share.1));
        for share in by_remainder.into_iter().take(spare) {
            share.0 = share.0.saturating_add(1);
        }
        let [(added, _), (skipped, _), (maybed, _)] = shares.as_slice() else {
            return None;
        };
        Some(Self {
            added: *added,
            skipped: *skipped,
            maybed: *maybed,
        })
    }

    /// The bar's segments left to right, each outcome with its percent.
    #[must_use]
    pub fn segments(self) -> [(RateKind, u32); 3] {
        [
            (RateKind::Added, self.added),
            (RateKind::Skipped, self.skipped),
            (RateKind::Maybed, self.maybed),
        ]
    }
}

/// One row of the Card roles or Oracle tags table: a role or tag, how its dealt cards split, and how many of the added ones came back out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutcomeRow {
    /// The role or oracle tag slug, the row's identity and what a tap on it reveals.
    pub key: String,
    /// What the row's chip reads: the role's short label or the tag's display name.
    pub label: String,
    /// Whether a tap opens something under the row: always, a role with no swiped tag under it opening a note that says so.
    pub revealable: bool,
    /// The dealt cards' split.
    pub split: Split,
    /// The added cards later removed, as a whole percent of the added; `None` with none added.
    pub removed: Option<u32>,
}

impl OutcomeRow {
    /// The row for `outcomes`; `None` with no card dealt.
    fn new(
        key: &str,
        label: String,
        revealable: bool,
        outcomes: &HttpSwipeOutcomes,
    ) -> Option<Self> {
        Some(Self {
            key: key.to_owned(),
            label,
            revealable,
            split: Split::of(outcomes)?,
            removed: RateKind::Removed.percent(outcomes),
        })
    }

    /// Every percent in words, what a pointer resting on the row's bars and a screen reader get: "Added 40%, Skipped 50%, Maybeboard 10%, Removed 25% of added".
    #[must_use]
    pub fn detail(&self) -> String {
        let mut parts: Vec<String> = self
            .split
            .segments()
            .into_iter()
            .map(|(kind, pct)| format!("{} {pct}%", kind.label()))
            .collect();
        if let Some(removed) = self.removed {
            parts.push(format!("{} {removed}% of added", RateKind::Removed.label()));
        }
        parts.join(", ")
    }
}

/// A count as a float, capped at `u32::MAX`, far past any real count.
fn float(n: u64) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// One row per role with a dealt card, labeled by the role's short name, highest added share first and then in the server's order. Every role reveals, the swiped tags under it or a note that it has none.
#[must_use]
pub fn role_rows(roles: &[HttpRoleRates]) -> Vec<OutcomeRow> {
    let mut rows: Vec<OutcomeRow> = roles
        .iter()
        .filter_map(|role| {
            OutcomeRow::new(
                &role.role,
                card_role::role_label(&role.role),
                /* revealable */ true,
                &role.outcomes,
            )
        })
        .collect();
    rows.sort_by_key(|row| Reverse(row.split.added));
    rows
}

/// The user's swiped tags under `role`, in the server's order.
#[must_use]
pub fn tags_under(role: &str, tags: &[HttpTagRates]) -> Vec<String> {
    tags.iter()
        .filter(|t| t.role == role)
        .map(|t| t.tag.clone())
        .collect()
}

/// Other players' share across every tag sent, the rate a tag few of them have been dealt starts from. Even odds with nothing to go on.
#[must_use]
pub fn baseline(kind: RateKind, tags: &[HttpTagRates]) -> f64 {
    let (count, of) = tags.iter().fold((0_u64, 0_u64), |(count, of), t| {
        let (c, o) = kind.parts(&t.everyone);
        (count.saturating_add(c), of.saturating_add(o))
    });
    if of == 0 {
        EVEN_ODDS
    } else {
        float(count) / float(of)
    }
}

/// How much a tag's share stands out for the user: their count times the log of their rate over other players', the others' rate smoothed toward `baseline` by [`PASS_BASELINE_WEIGHT`] cards. `None` when the user's rate is no higher.
#[must_use]
pub fn lift_score(kind: RateKind, tag: &HttpTagRates, baseline: f64) -> Option<f64> {
    let (count, of) = kind.parts(&tag.outcomes);
    if count == 0 || of == 0 {
        return None;
    }
    let (theirs, their_of) = kind.parts(&tag.everyone);
    let mine = float(count) / float(of);
    let others = (float(theirs) + PASS_BASELINE_WEIGHT * baseline)
        / (float(their_of) + PASS_BASELINE_WEIGHT);
    (others > 0.0 && mine > others).then(|| float(count) * (mine / others).ln())
}

/// A tag's best [`lift_score`] over every kind, each against that kind's baseline in `baselines`. `None` when the tag stands out on none.
fn best_lift(tag: &HttpTagRates, baselines: &[(RateKind, f64)]) -> Option<f64> {
    baselines
        .iter()
        .filter_map(|&(kind, baseline)| lift_score(kind, tag, baseline))
        .max_by(f64::total_cmp)
}

/// The [`TAG_ROWS`] tags that stand out most from other players on any one outcome, keyed by slug and labeled by display name, drawn highest added share first and then in the server's order. Empty when no tag stands out on any.
#[must_use]
pub fn tag_rows(tags: &[HttpTagRates]) -> Vec<OutcomeRow> {
    let baselines = RateKind::ALL.map(|kind| (kind, baseline(kind, tags)));
    let mut scored: Vec<(&HttpTagRates, f64)> = tags
        .iter()
        .filter_map(|t| best_lift(t, &baselines).map(|score| (t, score)))
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.tag.cmp(&b.0.tag)));
    let top: HashSet<&str> = scored
        .iter()
        .take(TAG_ROWS)
        .map(|(tag, _)| tag.tag.as_str())
        .collect();
    let mut rows: Vec<OutcomeRow> = tags
        .iter()
        .filter(|tag| top.contains(tag.tag.as_str()))
        .filter_map(|tag| {
            OutcomeRow::new(
                &tag.tag,
                oracle_tag::display_name(&tag.tag),
                /* revealable */ true,
                &tag.outcomes,
            )
        })
        .collect();
    rows.sort_by_key(|row| Reverse(row.split.added));
    rows
}
