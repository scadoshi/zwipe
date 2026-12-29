use chrono::Weekday;
use zwipe_core::http::contracts::suggestions::HttpActivity;

use super::*;

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn day(on: NaiveDate, swipes: u32, searches: u32) -> HttpActivityDay {
    HttpActivityDay {
        day: on,
        swipes,
        searches,
    }
}

fn outcomes(added: u64, skipped: u64, maybed: u64, removed: u64) -> HttpSwipeOutcomes {
    HttpSwipeOutcomes {
        added,
        skipped,
        maybed,
        removed,
    }
}

fn tag(
    slug: &str,
    role: &str,
    mine: HttpSwipeOutcomes,
    everyone: HttpSwipeOutcomes,
) -> HttpTagRates {
    HttpTagRates {
        tag: slug.to_owned(),
        role: role.to_owned(),
        outcomes: mine,
        everyone,
    }
}

fn empty(through: NaiveDate) -> HttpActivity {
    HttpActivity {
        through,
        days: Vec::new(),
        outcomes: HttpSwipeOutcomes::default(),
        roles: Vec::new(),
        tags: Vec::new(),
        passes: Vec::new(),
    }
}

#[test]
fn the_year_is_every_day_in_week_columns_ending_on_through() {
    let through = date(2026, 10, 27);
    let layout = heat_layout(through, &[]);
    assert_eq!(layout.cells.len(), 371, "every day of the reach");
    let last = layout.cells.last().unwrap();
    assert_eq!(last.date, through);
    assert_eq!(last.row, 2, "Oct 27 2026 is a Tuesday");
    assert!(layout.cells.iter().all(|c| c.level == 0 && !c.peak));
    assert_eq!(layout.columns, last.column + 1);
    assert_eq!(layout.columns, 54);
    let first = &layout.cells[0];
    assert_eq!(first.date, date(2025, 10, 22));
    assert_eq!((first.column, first.row), (0, 3), "a Wednesday start");
    assert_eq!(
        layout.index_at(last.column, last.row),
        Some(370),
        "the last cell by place"
    );
    assert_eq!(
        layout.index_at(0, 0),
        None,
        "before the start is off the grid"
    );
}

#[test]
fn a_saturday_through_fills_53_columns() {
    let through = date(2026, 10, 31);
    assert_eq!(through.weekday(), Weekday::Sat);
    let layout = heat_layout(through, &[]);
    assert_eq!(layout.cells[0].row, 0, "the start is a Sunday");
    assert_eq!(layout.columns, 53);
}

#[test]
fn busy_days_shade_by_quarter_and_empty_days_stay_blank() {
    let through = date(2026, 10, 27);
    let days: Vec<HttpActivityDay> = (1..=8)
        .map(|n| {
            day(
                through - Duration::days(n),
                u32::try_from(n).unwrap() * 10,
                0,
            )
        })
        .collect();
    let layout = heat_layout(through, &days);
    let level_on = |d: NaiveDate| layout.cells.iter().find(|c| c.date == d).unwrap().level;
    assert_eq!(level_on(through), 0, "no activity today");
    assert_eq!(level_on(through - Duration::days(1)), 1, "the quietest");
    assert_eq!(level_on(through - Duration::days(4)), 2);
    assert_eq!(level_on(through - Duration::days(6)), 3);
    assert_eq!(level_on(through - Duration::days(8)), 4, "the busiest");
}

#[test]
fn the_level_reads_quartiles_of_the_busy_days() {
    let busy = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    assert_eq!(level(0, &busy), 0);
    assert_eq!(level(3, &busy), 1);
    assert_eq!(level(4, &busy), 2);
    assert_eq!(level(5, &busy), 2);
    assert_eq!(level(7, &busy), 3);
    assert_eq!(level(8, &busy), 4);
    assert_eq!(level(5, &[]), 0, "no busy days");
}

#[test]
fn searches_count_with_swipes() {
    let through = date(2026, 10, 27);
    let layout = heat_layout(through, &[day(through, 0, 3)]);
    let last = layout.cells.last().unwrap();
    assert_eq!((last.swipes, last.searches, last.level), (0, 3, 1));
}

#[test]
fn a_spike_is_a_peak() {
    let through = date(2026, 10, 27);
    let mut days: Vec<HttpActivityDay> = (1..=10)
        .map(|n| day(through - Duration::days(n), 5, 0))
        .collect();
    days.push(day(through, 200, 0));
    let layout = heat_layout(through, &days);
    let peaks: Vec<NaiveDate> = layout
        .cells
        .iter()
        .filter(|c| c.peak)
        .map(|c| c.date)
        .collect();
    assert_eq!(peaks, [through]);
}

#[test]
fn peaks_are_the_biggest_past_four_times_the_median() {
    assert_eq!(
        chart_math::peak_indices(&[0, 2, 3, 4, 20, 40], 4, 12),
        [5, 4]
    );
    assert_eq!(chart_math::peak_indices(&[0], 4, 12), [0_usize; 0]);
    assert_eq!(chart_math::peak_indices(&[], 4, 12), [0_usize; 0]);
    let mut steady = vec![10; 20];
    steady.push(45);
    assert_eq!(chart_math::peak_indices(&steady, 4, 12), [20]);
    assert_eq!(
        chart_math::peak_indices(&[1, 1, 1, 1, 1, 9, 8, 7], 4, 2),
        [5, 6]
    );
}

#[test]
fn at_most_twelve_peaks_light_up() {
    let through = date(2026, 10, 27);
    let mut days: Vec<HttpActivityDay> = (1..=40)
        .map(|n| day(through - Duration::days(n), 1, 0))
        .collect();
    days.extend((41..=60).map(|n| day(through - Duration::days(n), 100, 0)));
    let layout = heat_layout(through, &days);
    assert_eq!(layout.cells.iter().filter(|c| c.peak).count(), 12);
}

#[test]
fn months_are_labeled_apart_and_in_order() {
    let layout = heat_layout(date(2026, 10, 27), &[]);
    for pair in layout.months.windows(2) {
        assert!(pair[1].0 >= pair[0].0 + LABEL_SPAN, "{:?}", layout.months);
    }
    assert_eq!(layout.months.last().unwrap().1, "Oct");
    // The year starts Oct 22 2025, a Wednesday: its first Sunday is Oct 26, labeled
    // "Oct" at column 1, popped by "Nov" at column 2.
    assert_eq!(layout.months[0], (2, "Nov".to_owned()));
}

#[test]
fn weekday_labels_sit_on_monday_wednesday_and_friday() {
    assert_eq!(WEEKDAY_LABELS, [(1, "Mon"), (3, "Wed"), (5, "Fri")]);
}

#[test]
fn the_year_rests_as_its_totals_and_span() {
    let on = date(2026, 10, 3);
    let days = [day(on, 1200, 2), day(on, 34, 0)];
    assert_eq!(year_tags(&days), ["1,234 swipes", "2 searches"]);
    assert_eq!(year_tags(&[]), ["0 swipes", "0 searches"]);
    assert_eq!(year_tags(&[day(on, 1, 1)]), ["1 swipe", "1 search"]);
}

#[test]
fn a_day_reads_as_its_swipes_searches_and_date() {
    let on = date(2026, 10, 3);
    let cell = |swipes, searches| DayCell {
        column: 0,
        row: 0,
        level: 0,
        peak: false,
        date: on,
        swipes,
        searches,
    };
    assert_eq!(day_tags(&cell(0, 0)), ["0 swipes", "0 searches", "Oct 3"]);
    assert_eq!(
        day_tags(&cell(1200, 1)),
        ["1,200 swipes", "1 search", "Oct 3"]
    );
    assert_eq!(counted(1, "skip", "skips"), "1 skip");
    assert_eq!(counted(2_500, "skip", "skips"), "2,500 skips");
}

#[test]
fn outcomes_scale_against_the_largest() {
    let bars = outcome_bars(&outcomes(5, 20, 0, 1));
    let rows: Vec<(&str, u64, u32)> = bars
        .iter()
        .map(|b| (b.label.as_str(), b.count, b.pct))
        .collect();
    assert_eq!(
        rows,
        [
            ("Added", 5, 25),
            ("Skipped", 20, 100),
            ("Maybeboard", 0, 0),
            ("Removed", 1, 5)
        ]
    );
    assert!(
        outcome_bars(&HttpSwipeOutcomes::default())
            .iter()
            .all(|b| b.pct == 0),
        "nothing over a top of one"
    );
}

#[test]
fn anything_at_all_counts_as_activity() {
    let through = date(2026, 10, 27);
    assert!(!has_anything(&empty(through)));
    let mut with_day = empty(through);
    with_day.days.push(day(through, 1, 0));
    assert!(has_anything(&with_day));
    let mut with_removed = empty(through);
    with_removed.outcomes.removed = 1;
    assert!(has_anything(&with_removed));
    assert!(has_outcomes(&with_removed.outcomes));
    let mut with_tag = empty(through);
    with_tag
        .tags
        .push(tag("t", "ramp", outcomes(0, 0, 0, 0), outcomes(0, 0, 0, 0)));
    assert!(has_anything(&with_tag));
}

#[test]
fn removed_is_a_share_of_the_added_cards_and_the_rest_of_the_dealt() {
    let o = outcomes(4, 5, 1, 1);
    assert_eq!(RateKind::Added.parts(&o), (4, 10));
    assert_eq!(RateKind::Removed.parts(&outcomes(2, 0, 0, 5)), (2, 2));
    assert_eq!(RateKind::Added.percent(&o), Some(40));
    assert_eq!(RateKind::Skipped.percent(&o), Some(50));
    assert_eq!(RateKind::Maybed.percent(&o), Some(10));
    assert_eq!(RateKind::Removed.percent(&o), Some(25));
    assert_eq!(
        RateKind::Removed.percent(&outcomes(0, 9, 0, 0)),
        None,
        "nothing added"
    );
    assert_eq!(
        RateKind::ALL.map(RateKind::label),
        ["Added", "Skipped", "Maybeboard", "Removed"]
    );
}

#[test]
fn a_share_rounds_to_the_nearest_percent() {
    let removed = |added, removed| RateKind::Removed.percent(&outcomes(added, 0, 0, removed));
    assert_eq!(removed(80, 3), Some(4), "3.75 rounds up");
    assert_eq!(removed(80, 1), Some(1), "1.25 rounds down");
    assert_eq!(removed(200, 1), Some(1), "a half rounds up");
    assert_eq!(removed(2, 5), Some(100), "never over the added");
}

#[test]
fn a_split_rounds_to_whole_percents_that_fill_the_bar() {
    let split = |o| Split::of(&o).map(|s| (s.added, s.skipped, s.maybed));
    assert_eq!(split(outcomes(4, 5, 1, 1)), Some((40, 50, 10)));
    assert_eq!(
        split(outcomes(1, 2, 0, 0)),
        Some((33, 67, 0)),
        "the spare percent goes to the largest remainder"
    );
    assert_eq!(
        split(outcomes(1, 1, 1, 0)),
        Some((34, 33, 33)),
        "added takes it on a tie"
    );
    assert_eq!(split(outcomes(0, 0, 0, 3)), None, "nothing dealt");
    assert_eq!(
        Split::of(&outcomes(4, 5, 1, 0)).map(Split::segments),
        Some([
            (RateKind::Added, 40),
            (RateKind::Skipped, 50),
            (RateKind::Maybed, 10)
        ])
    );
}

#[test]
fn role_rows_sort_by_added_share_and_every_role_reveals() {
    let role = |slug: &str, o| HttpRoleRates {
        role: slug.to_owned(),
        outcomes: o,
    };
    let swiped = [tag(
        "mana-rock",
        "ramp",
        outcomes(5, 5, 0, 0),
        outcomes(0, 0, 0, 0),
    )];
    let rows = role_rows(&[
        role("ramp", outcomes(1, 2, 0, 0)),
        role("removal", outcomes(9, 1, 0, 3)),
        role("card_draw", outcomes(0, 0, 0, 0)),
    ]);
    let rows: Vec<(String, String, u32, Option<u32>, bool)> = rows
        .into_iter()
        .map(|r| (r.key, r.label, r.split.added, r.removed, r.revealable))
        .collect();
    assert_eq!(
        rows,
        [
            (
                "removal".to_owned(),
                "Removal".to_owned(),
                90,
                Some(33),
                true
            ),
            ("ramp".to_owned(), "Ramp".to_owned(), 33, Some(0), true)
        ],
        "a role with nothing dealt is left out"
    );
    assert_eq!(tags_under("ramp", &swiped), ["mana-rock"]);
    assert_eq!(tags_under("removal", &swiped), Vec::<String>::new());
}

#[test]
fn ties_keep_the_servers_order() {
    let role = |slug: &str| HttpRoleRates {
        role: slug.to_owned(),
        outcomes: outcomes(1, 1, 0, 0),
    };
    let keys: Vec<String> = role_rows(&[role("b"), role("a")])
        .into_iter()
        .map(|r| r.key)
        .collect();
    assert_eq!(keys, ["b", "a"]);
}

#[test]
fn a_row_reads_every_percent_and_no_removed_share_with_nothing_added() {
    let role = |o| HttpRoleRates {
        role: "ramp".to_owned(),
        outcomes: o,
    };
    let rows = role_rows(&[role(outcomes(4, 5, 1, 1))]);
    let row = rows.first().expect("the role has dealt cards");
    assert_eq!(
        row.detail(),
        "Added 40%, Skipped 50%, Maybeboard 10%, Removed 25% of added"
    );
    let rows = role_rows(&[role(outcomes(0, 4, 0, 0))]);
    let row = rows.first().expect("the role has dealt cards");
    assert_eq!(row.removed, None);
    assert_eq!(row.detail(), "Added 0%, Skipped 100%, Maybeboard 0%");
}

#[test]
fn the_baseline_is_everyones_share_or_even_odds() {
    let tags = [
        tag("a", "ramp", outcomes(0, 0, 0, 0), outcomes(1, 3, 0, 0)),
        tag("b", "ramp", outcomes(0, 0, 0, 0), outcomes(1, 5, 0, 0)),
    ];
    assert!((baseline(RateKind::Added, &tags) - 0.2).abs() < 1e-9);
    assert!((baseline(RateKind::Added, &[]) - 0.5).abs() < 1e-9);
}

#[test]
fn a_lift_needs_a_share_above_everyone_elses() {
    let standout = tag("x", "ramp", outcomes(1, 9, 0, 0), outcomes(80, 20, 0, 0));
    let score = lift_score(RateKind::Skipped, &standout, 0.5).unwrap();
    // mine 0.9, others (20 + 5) / 110.
    let expected = 9.0 * (0.9_f64 / (25.0 / 110.0)).ln();
    assert!((score - expected).abs() < 1e-9, "{score}");
    assert_eq!(
        lift_score(RateKind::Added, &standout, 0.5),
        None,
        "lower than theirs"
    );
    let nothing = tag("y", "ramp", outcomes(0, 0, 0, 0), outcomes(1, 1, 0, 0));
    assert_eq!(lift_score(RateKind::Added, &nothing, 0.5), None);
}

#[test]
fn a_tag_stands_out_on_its_best_outcome() {
    // Skipped less than other players, but added far more.
    let kept = tag("kept", "ramp", outcomes(8, 2, 0, 0), outcomes(10, 90, 0, 0));
    assert_eq!(lift_score(RateKind::Skipped, &kept, 0.9), None);
    let keys: Vec<String> = tag_rows(&[kept]).into_iter().map(|r| r.key).collect();
    assert_eq!(keys, ["kept"]);
}

#[test]
fn a_tag_swiped_as_other_players_swipe_it_is_left_out() {
    let same = tag("same", "ramp", outcomes(5, 5, 0, 0), outcomes(50, 50, 0, 0));
    let unswiped = tag("new", "ramp", outcomes(0, 0, 0, 0), outcomes(50, 50, 0, 0));
    assert_eq!(tag_rows(&[same, unswiped]), Vec::<OutcomeRow>::new());
}

#[test]
fn the_tag_table_draws_its_rows_highest_added_share_first() {
    let sharp = tag(
        "sharp",
        "ramp",
        outcomes(1, 9, 0, 0),
        outcomes(90, 10, 0, 0),
    );
    let steady = tag(
        "steady",
        "ramp",
        outcomes(40, 60, 0, 0),
        outcomes(90, 10, 0, 0),
    );
    let rows: Vec<(String, u32, u32, bool)> = tag_rows(&[sharp, steady])
        .into_iter()
        .map(|r| (r.label, r.split.added, r.split.skipped, r.revealable))
        .collect();
    assert_eq!(
        rows,
        [
            ("Steady".to_owned(), 40, 60, true),
            ("Sharp".to_owned(), 10, 90, true)
        ]
    );
}

#[test]
fn tags_with_one_added_share_keep_the_servers_order() {
    let passed = |slug: &str| tag(slug, "ramp", outcomes(1, 9, 0, 0), outcomes(90, 10, 0, 0));
    let keys: Vec<String> = tag_rows(&[passed("z"), passed("a")])
        .into_iter()
        .map(|r| r.key)
        .collect();
    assert_eq!(keys, ["z", "a"]);
}

#[test]
fn a_tag_row_is_keyed_by_slug_and_labeled_by_display_name() {
    let rock = tag(
        "mana-rock",
        "ramp",
        outcomes(1, 9, 0, 0),
        outcomes(90, 10, 0, 0),
    );
    let rows = tag_rows(&[rock]);
    let row = rows.first().expect("the tag stands out");
    assert_eq!(row.key, "mana-rock");
    assert_eq!(row.label, "Mana rock");
}

#[test]
fn a_single_maybeboard_over_other_players_rate_still_shows() {
    let tags: Vec<HttpTagRates> = (0..3)
        .map(|i| {
            tag(
                &format!("t{i}"),
                "ramp",
                outcomes(0, 19, 1, 0),
                outcomes(60, 37, 3, 0),
            )
        })
        .collect();
    assert_eq!(tag_rows(&tags).len(), 3);
}

#[test]
fn the_tag_table_shows_at_most_its_rows() {
    let tags: Vec<HttpTagRates> = (0..20)
        .map(|i| {
            tag(
                &format!("t{i:02}"),
                "ramp",
                outcomes(0, 20, 0, 0),
                outcomes(90, 10, 0, 0),
            )
        })
        .collect();
    let keys: Vec<String> = tag_rows(&tags).into_iter().map(|r| r.key).collect();
    assert_eq!(keys.len(), TAG_ROWS);
    assert_eq!(
        keys.first().map(String::as_str),
        Some("t00"),
        "ties go by slug"
    );
    assert_eq!(keys.last().map(String::as_str), Some("t09"));
}

#[test]
fn a_year_before_the_first_date_has_no_grid() {
    let layout = heat_layout(NaiveDate::MIN, &[]);
    assert_eq!(layout.cells, Vec::new());
    assert_eq!(layout.columns, 0);
}

#[test]
fn a_year_ending_on_the_last_date_stops_there() {
    let layout = heat_layout(NaiveDate::MAX, &[]);
    assert_eq!(layout.cells.last().map(|c| c.date), Some(NaiveDate::MAX));
}

#[test]
fn the_year_line_reads_the_year_for_screen_readers() {
    assert_eq!(year_line(&[]), "0 swipes and 0 searches in the last year");
    let on = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
    assert_eq!(
        year_line(&[day(on, 1, 1), day(on, 1_233, 0)]),
        "1,234 swipes and 1 search in the last year"
    );
}

#[test]
fn a_bar_reveals_unless_opted_out() {
    let bar = Bar::new("ramp", 3, 100);
    assert!(bar.revealable, "new bars reveal");
    assert_eq!(bar.key, "ramp", "the key is the label");
    let plain = bar.clone().with_no_reveal();
    assert!(!plain.revealable);
    assert_eq!(
        (plain.key, plain.label, plain.count, plain.pct),
        (bar.key, bar.label, bar.count, bar.pct),
        "only the reveal changes"
    );
}

#[test]
fn the_totals_columns_light_in_their_action_colors() {
    let tones: Vec<(String, Option<Tone>)> = outcome_bars(&outcomes(1, 2, 3, 4))
        .into_iter()
        .map(|b| (b.label, b.tone))
        .collect();
    assert_eq!(
        tones,
        [
            ("Added".to_owned(), Some(Tone::Add)),
            ("Skipped".to_owned(), Some(Tone::Pass)),
            ("Maybeboard".to_owned(), Some(Tone::SetAside)),
            ("Removed".to_owned(), Some(Tone::Remove)),
        ]
    );
}
