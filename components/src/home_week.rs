//! Home's week chart, the page's last section: the "This week" heading, one line weighing the
//! week's swipes against the same days last week, then a bar per day from Monday to Sunday, each
//! stacked from its outcomes and scaled to the week's busiest day, with the day's letter under
//! it and a one-line key. While a day is hovered or focused its breakdown takes the summary line's
//! place, in the same row. Signed out, the section is not drawn. A section is a heading and
//! space, never a box. The look is the `.home-week*` rules in `magic.css`.

use dioxus::prelude::*;
use zwipe_ui::screens::home::{self, DayBar, DayFill, Outcome, WeekTotals, WeekView};

use crate::LoadFailed;

/// How many days the chart holds, Monday to Sunday.
const DAYS: usize = 7;

/// The week chart for `week`: the chart, its ghost while the week loads, the failure with
/// `on_retry` when none is held, or nothing at all signed out. The ghost has the key's shape when
/// `ghost_key`, which is for a week expected to have a swipe.
#[component]
pub fn HomeWeek(
    week: WeekView,
    #[props(default = true)] ghost_key: bool,
    #[props(default)] on_retry: Option<EventHandler>,
) -> Element {
    let loading = matches!(week, WeekView::Loading);
    let body = match week {
        WeekView::SignedOut => return rsx! {},
        WeekView::Loaded(totals) => chart(&totals),
        WeekView::Loading => ghost(ghost_key),
        WeekView::Failed => rsx! {
            LoadFailed {
                message: home::WEEK_FAILED,
                on_retry: move |()| {
                    if let Some(on_retry) = on_retry {
                        on_retry.call(());
                    }
                },
                class: "home-section-line",
            }
        },
    };
    rsx! {
        section { class: "home-week",
            div { class: "home-section-head",
                h2 {
                    // While the week loads its heading ghosts with the chart.
                    if loading {
                        span { class: "ghost-box", "aria-hidden": "true", {home::THIS_WEEK} }
                    } else {
                        {home::THIS_WEEK}
                    }
                }
            }
            {body}
        }
    }
}

/// `line` with its first letter in upper case.
fn capitalized(line: &str) -> String {
    let mut letters = line.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The summary line with each day's breakdown stacked in its row, the seven days and, once the
/// week has a swipe, the key. A breakdown and its day carry the same `data-day`, which is how
/// the style sheet shows the one for the day under the mouse or focus.
fn chart(totals: &WeekTotals) -> Element {
    let has_swipes = totals.this_week > 0;
    let bars = totals.bars();
    let details = bars.iter().enumerate().filter_map(|(index, bar)| {
        let detail = bar.detail.as_deref()?;
        // The hovered day's letter already shows which day; its name stays in the label read
        // aloud, not in the line.
        let shown = detail.split_once(": ").map_or(detail, |(_, rest)| rest);
        Some((index, capitalized(shown)))
    });
    rsx! {
        div { class: "home-week-body",
            div { class: "home-week-head",
                p { class: "home-week-line", {totals.summary()} }
                for (index, detail) in details {
                    span {
                        key: "{index}",
                        class: "home-week-detail",
                        "data-day": "{index}",
                        "aria-hidden": "true",
                        {detail}
                    }
                }
            }
            div { class: "home-week-days", role: "list",
                for (index, bar) in bars.into_iter().enumerate() {
                    Day { key: "{index}", index, bar }
                }
            }
            if has_swipes {
                div { class: "home-week-key",
                    for outcome in Outcome::ALL {
                        span { key: "{outcome.word()}", class: "home-week-key-item {tone(outcome)}",
                            span { class: "home-week-swatch", "aria-hidden": "true" }
                            {outcome.label()}
                        }
                    }
                }
            }
        }
    }
}

/// One day: its slot with the bar in it and its letter, with its breakdown as its label. Every
/// day draws the same faint slot, so an empty week reads evenly; a day still to come takes no
/// focus.
#[component]
fn Day(index: usize, bar: DayBar) -> Element {
    let DayBar {
        letter,
        today,
        fill,
        detail,
    } = bar;
    let mut class = String::from("home-week-day");
    if today {
        class.push_str(" today");
    }
    if fill == DayFill::ToCome {
        class.push_str(" to-come");
    }
    let focusable = detail.as_ref().map(|_| "0");
    let segment_count = match &fill {
        DayFill::Swiped { segments, .. } => segments.len(),
        DayFill::ToCome | DayFill::Empty => 0,
    };
    rsx! {
        div {
            class,
            role: "listitem",
            "data-day": "{index}",
            tabindex: focusable,
            "aria-label": detail,
            div { class: "home-week-slot",
                if let DayFill::Swiped { height_pct, segments } = fill {
                    div {
                        class: "home-week-bar",
                        style: "--height: {height_pct}; --segments: {segment_count};",
                        for segment in segments {
                            span {
                                key: "{segment.outcome.word()}",
                                class: "home-week-seg {tone(segment.outcome)}",
                                style: "--count: {segment.count};",
                            }
                        }
                    }
                }
            }
            span { class: "home-week-letter", "aria-hidden": "true", {letter} }
        }
    }
}

/// The class that colors an outcome's segment and key swatch.
fn tone(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Added => "home-week-added",
        Outcome::Maybe => "home-week-maybe",
        Outcome::Removed => "home-week-removed",
        Outcome::Skipped => "home-week-skipped",
    }
}

/// The chart's ghost while the week loads: the line, seven slots with their letters and, when
/// `key`, the key, each a bare shape in its place.
fn ghost(key: bool) -> Element {
    rsx! {
        div { class: "home-week-body", "aria-hidden": "true",
            div { class: "home-week-head",
                span { class: "skeleton-bar ghost-text home-week-line-ghost" }
            }
            div { class: "home-week-days",
                for index in 0..DAYS {
                    div { key: "{index}", class: "home-week-day",
                        span { class: "skeleton-bar home-week-slot" }
                        span { class: "skeleton-bar home-week-letter" }
                    }
                }
            }
            if key {
                span { class: "skeleton-bar ghost-text home-week-key-ghost" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use zwipe_core::http::contracts::suggestions::HttpSwipeOutcomes;
    use zwipe_ui::screens::home::WeekDay;

    use super::*;

    /// Monday the 14th to Sunday the 20th of December 2026, through Wednesday: Monday with
    /// swipes, Tuesday with none.
    fn midweek(this_week: u64, last_week: u64) -> WeekView {
        let mut next = NaiveDate::from_ymd_opt(2026, 12, 14);
        let days = [0_u8, 1, 2, 3, 4, 5, 6].map(|index| {
            let day = next.unwrap();
            next = day.succ_opt();
            WeekDay {
                day,
                outcomes: match index {
                    0 => Some(HttpSwipeOutcomes {
                        added: 4,
                        skipped: 9,
                        maybed: 2,
                        removed: 1,
                    }),
                    1 | 2 => Some(HttpSwipeOutcomes::default()),
                    _ => None,
                },
            }
        });
        WeekView::Loaded(WeekTotals {
            days,
            this_week,
            last_week,
        })
    }

    fn render(week: &WeekView) -> String {
        let week = *week;
        dioxus_ssr::render_element(rsx! {
            HomeWeek { week }
        })
    }

    #[test]
    fn the_week_draws_its_heading_line_days_and_key() {
        let html = render(&midweek(16, 10));
        assert!(html.contains("<h2>This week</h2>"), "{html}");
        assert!(
            html.contains("16 swipes, 6 more than this time last week"),
            "{html}"
        );
        assert_eq!(html.matches(r#"role="listitem""#).count(), 7, "{html}");
        assert_eq!(
            html.matches("class=\"home-week-bar\"").count(),
            1,
            "only Monday has a bar: {html}"
        );
        assert_eq!(html.matches("home-week-seg ").count(), 4, "{html}");
        assert!(
            html.contains(r#"aria-label="Mon: 4 added, 2 maybe, 1 removed, 9 skipped""#),
            "{html}"
        );
        assert!(html.contains(r#"aria-label="Tue: no swipes""#), "{html}");
        assert!(
            html.contains(r#"class="home-week-day today""#),
            "Wednesday is today: {html}"
        );
        assert_eq!(html.matches("home-week-day to-come").count(), 4, "{html}");
        assert_eq!(
            html.matches(r#"tabindex="0""#).count(),
            3,
            "only days that have come take focus: {html}"
        );
        assert!(html.contains("home-week-key"), "{html}");
        assert!(!html.contains("skeleton"), "{html}");
    }

    #[test]
    fn each_day_that_has_come_stacks_its_breakdown_in_the_summary_row() {
        let html = render(&midweek(16, 10));
        let head = html.find(r#"class="home-week-head""#).unwrap();
        let days = html.find(r#"class="home-week-days""#).unwrap();
        let row = html.get(head..days).unwrap();
        assert!(row.contains("home-week-line"), "{row}");
        assert_eq!(
            row.matches(r#"class="home-week-detail""#).count(),
            3,
            "Monday to Wednesday: {row}"
        );
        for (day, words) in [
            (0, "4 added, 2 maybe, 1 removed, 9 skipped"),
            (1, "No swipes"),
            (2, "No swipes"),
        ] {
            let detail = format!(r#"data-day="{day}" aria-hidden="true">{words}</span>"#);
            assert!(row.contains(&detail), "{detail}: {row}");
            let chart = html.get(days..).unwrap();
            assert_eq!(
                chart.matches(&format!(r#"data-day="{day}""#)).count(),
                1,
                "the day its breakdown answers to: {chart}"
            );
        }
        assert!(!html.contains("stat-chip"), "no floating chip: {html}");
    }

    #[test]
    fn signed_out_the_chart_is_not_drawn() {
        let html = render(&WeekView::SignedOut);
        assert!(!html.contains("home-week"), "{html}");
        assert!(!html.contains(home::THIS_WEEK), "{html}");
    }

    #[test]
    fn a_week_with_no_swipes_says_so_in_one_line_with_no_key() {
        let html = render(&midweek(0, 30));
        assert!(html.contains(home::NO_SWIPES), "{html}");
        assert!(
            !html.contains("home-week-key"),
            "no key without a swipe: {html}"
        );
        assert!(!html.contains("0 swipes"), "{html}");
    }

    #[test]
    fn a_week_expected_to_have_no_swipe_loads_with_no_key() {
        let ghost = |ghost_key| {
            dioxus_ssr::render_element(rsx! {
                HomeWeek { week: WeekView::Loading, ghost_key }
            })
        };
        let without = ghost(false);
        assert!(!without.contains("home-week-key"), "{without}");
        assert!(without.contains("home-week-line-ghost"), "{without}");
        assert!(ghost(true).contains("home-week-key-ghost"));
    }

    #[test]
    fn the_loading_chart_ghosts_with_no_words() {
        let html = render(&WeekView::Loading);
        assert_eq!(
            html.matches("skeleton-bar home-week-slot").count(),
            DAYS,
            "{html}"
        );
        assert!(html.contains("home-week-line-ghost"), "{html}");
        assert!(
            html.contains(
                r#"<h2><span class="ghost-box" aria-hidden="true">This week</span></h2>"#
            ),
            "the heading ghosts too: {html}"
        );
        assert!(!html.contains("swipe"), "{html}");
        assert!(!html.contains("home-week-detail"), "{html}");
        for letter in ["M", "W", "F"] {
            assert!(!html.contains(&format!(">{letter}<")), "{html}");
        }
    }

    #[test]
    fn a_failed_week_is_one_quiet_line() {
        let html = render(&WeekView::Failed);
        assert!(
            html.contains(&home::WEEK_FAILED.replace('\'', "&#39;")),
            "{html}"
        );
        assert!(!html.contains("home-week-body"), "{html}");
    }

    #[test]
    fn a_failed_week_offers_retry_under_its_line() {
        let html = render(&WeekView::Failed);
        assert!(html.contains("load-failed"), "{html}");
        assert!(html.contains(crate::load_failed::RETRY), "{html}");
        assert!(
            !render(&midweek(16, 10)).contains(crate::load_failed::RETRY),
            "only a failed week"
        );
    }
}
