//! The card screen's numbers, as widgets: Decks, Swipes and, for a card that can lead a
//! Commander deck, As a commander. Decks ends with the card's EDHREC rank when Scryfall gives it
//! one. Each is a table whose first column names its rows and whose
//! other columns hold one figure each, so a widget's column labels fit its rows.
//!
//! The figures come from the card's stats route ([`HttpCardStats`]), which sends counts; the
//! rates are taken here, as whole percents rounded to the nearest. Add, Skip and Maybe are
//! shares of the times the card was dealt, which Dealt shows above them; Remove is a share of
//! the adds; Picks is a share of the times Swipe select dealt the card. A share of nothing has
//! no figure, and nothing is ever made up: before the stats arrive every figure is
//! [`Cell::Loading`].

use orangui_core::number;
use zwipe_core::http::contracts::card::{HttpCardStats, HttpCardSwipes, HttpCommanderPicks};

/// One cell after a row's label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    /// The stats haven't arrived.
    Loading,
    /// A count or a rate, ready to draw.
    Figure(String),
    /// No figure in this column, such as the deals' own rate or a share of nothing.
    Blank,
}

/// One row of a widget: its label, then a cell per column after the first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The row's name.
    pub label: &'static str,
    /// The row's figures, one per column after the label.
    pub cells: Vec<Cell>,
}

/// One stats widget: a fold titled `title` holding a table of `heads` over `rows`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Widget {
    /// The fold's title.
    pub title: &'static str,
    /// The column labels, the first naming the rows.
    pub heads: &'static [&'static str],
    /// The table's rows, in the order they show.
    pub rows: Vec<Row>,
    /// The line that stands in for the table once the stats are in and every count is zero.
    pub empty: Option<&'static str>,
}

/// The decks a card is in.
pub const DECKS: &str = "Decks";
/// How the card is swiped.
pub const SWIPES: &str = "Swipes";
/// The card as a commander.
pub const AS_COMMANDER: &str = "As a commander";

/// Decks' line for a card in no deck and with no EDHREC rank.
pub const NO_DECKS: &str = "Not in a deck yet";
/// Swipes' line for a card no swipe has dealt.
pub const NO_SWIPES: &str = "Not dealt in a swipe yet";
/// As a commander's line for a card that leads no deck and no pick has dealt.
pub const NO_COMMANDER_PICKS: &str = "Not leading a deck or dealt as a pick yet";

/// The line in the widgets' place when the card's stats failed to load.
pub const LOAD_FAILED: &str = "Couldn't load the card's stats";

/// The label of the row that holds the card's EDHREC rank.
pub const EDHREC_RANK: &str = "EDHREC rank";

/// The widgets for a card, `leads` when it can lead a Commander deck, over its `stats`, or every
/// figure [`Cell::Loading`] while they haven't arrived. `rank` is the card's EDHREC rank, which
/// ends Decks as `#1,234`; a card without one has no such row.
#[must_use]
pub fn widgets(stats: Option<&HttpCardStats>, leads: bool, rank: Option<i32>) -> Vec<Widget> {
    let rank = rank.and_then(|r| u64::try_from(r).ok()).map(|r| {
        let cell = if stats.is_some() {
            Cell::Figure(format!("#{}", number::with_separators(r)))
        } else {
            Cell::Loading
        };
        row(EDHREC_RANK, vec![cell])
    });
    let decks = Widget {
        title: DECKS,
        // "Value", since the rows mix deck counts with the EDHREC rank.
        heads: &["Stat", "Value"],
        rows: [
            row("In decks", vec![count(stats, |s| s.in_decks)]),
            row("MVP in decks", vec![count(stats, |s| s.mvp_decks)]),
        ]
        .into_iter()
        .chain(rank.clone())
        .collect(),
        empty: (rank.is_none()
            && stats.is_some_and(|s| s.in_decks == Some(0) && s.mvp_decks == Some(0)))
        .then_some(NO_DECKS),
    };
    let swipes = stats.map(|s| s.swipes.unwrap_or_default());
    let swipe = |label, kind: fn(&HttpCardSwipes) -> (u64, u64)| {
        row(label, share(swipes.as_ref().map(kind)))
    };
    let swipes_widget = Widget {
        title: SWIPES,
        heads: &["Stat", "Count", "Rate"],
        rows: vec![
            row("Dealt", vec![loaded(swipes.map(|s| s.shown)), Cell::Blank]),
            swipe("Add", |s| (s.added, s.shown)),
            swipe("Skip", |s| (s.skipped, s.shown)),
            swipe("Maybe", |s| (s.maybed, s.shown)),
            swipe("Remove", |s| (s.removed, s.added)),
        ],
        empty: swipes.is_some_and(|s| s.shown == 0).then_some(NO_SWIPES),
    };
    let picks = stats.map(|s| s.commander_picks.unwrap_or_default());
    let commander = Widget {
        title: AS_COMMANDER,
        heads: &["Stat", "Count", "Rate"],
        rows: vec![
            row(
                "Decks led",
                vec![count(stats, |s| s.decks_led), Cell::Blank],
            ),
            row(
                "Picks",
                share(picks.map(|p: HttpCommanderPicks| (p.selected, p.shown))),
            ),
        ],
        empty: (stats.is_some_and(|s| s.decks_led == Some(0))
            && picks.is_some_and(|p| p.shown == 0))
        .then_some(NO_COMMANDER_PICKS),
    };
    [decks, swipes_widget]
        .into_iter()
        .chain(leads.then_some(commander))
        .collect()
}

/// A row of `cells` under `label`.
fn row(label: &'static str, cells: Vec<Cell>) -> Row {
    Row { label, cells }
}

/// The cell for the count `field` reads from `stats`: loading while they haven't arrived, blank
/// when they don't carry it.
fn count(stats: Option<&HttpCardStats>, field: fn(&HttpCardStats) -> Option<u64>) -> Cell {
    let Some(stats) = stats else {
        return Cell::Loading;
    };
    field(stats).map_or(Cell::Blank, |n| Cell::Figure(number::with_separators(n)))
}

/// A count that is there once the stats are: loading until then.
fn loaded(n: Option<u64>) -> Cell {
    n.map_or(Cell::Loading, |n| Cell::Figure(number::with_separators(n)))
}

/// A count and its share of `of`: loading while the stats haven't arrived, and no rate when
/// there is nothing to take a share of.
fn share(parts: Option<(u64, u64)>) -> Vec<Cell> {
    let Some((n, of)) = parts else {
        return vec![Cell::Loading, Cell::Loading];
    };
    let rate = percent(n, of).map_or(Cell::Blank, |pct| Cell::Figure(format!("{pct}%")));
    vec![Cell::Figure(number::with_separators(n)), rate]
}

/// `n` as a whole percent of `of`, rounded to the nearest (a half rounds up) and at most 100;
/// `None` when `of` is zero.
fn percent(n: u64, of: u64) -> Option<u64> {
    n.min(of)
        .saturating_mul(100)
        .saturating_add(of / 2)
        .checked_div(of)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn figure(text: &str) -> Cell {
        Cell::Figure(text.to_owned())
    }

    /// The cells of the row labeled `label`, across every widget.
    fn cells(widgets: &[Widget], label: &str) -> Vec<Cell> {
        let Some(row) = widgets
            .iter()
            .flat_map(|w| &w.rows)
            .find(|r| r.label == label)
        else {
            panic!("no row {label}");
        };
        row.cells.clone()
    }

    /// Thinker's example answer.
    fn example() -> HttpCardStats {
        HttpCardStats {
            in_decks: Some(2),
            mvp_decks: Some(1),
            swipes: Some(HttpCardSwipes {
                shown: 50,
                added: 30,
                skipped: 15,
                maybed: 5,
                removed: 3,
            }),
            decks_led: Some(0),
            commander_picks: None,
        }
    }

    #[test]
    fn a_card_that_can_lead_adds_as_a_commander_after_decks_and_swipes() {
        let titles = |leads| -> Vec<&str> {
            widgets(Some(&example()), leads, None)
                .iter()
                .map(|w| w.title)
                .collect()
        };
        assert_eq!(titles(false), [DECKS, SWIPES]);
        assert_eq!(titles(true), [DECKS, SWIPES, AS_COMMANDER]);
    }

    #[test]
    fn the_deals_lead_the_swipes_and_every_row_names_the_count_in_its_count_column() {
        let w = widgets(Some(&example()), true, Some(1_234));
        let shape = |title: &str| -> (Vec<&str>, Vec<&str>) {
            let Some(widget) = w.iter().find(|w| w.title == title) else {
                panic!("no widget {title}");
            };
            (
                widget.heads.to_vec(),
                widget.rows.iter().map(|r| r.label).collect(),
            )
        };
        assert_eq!(
            shape(SWIPES),
            (
                vec!["Stat", "Count", "Rate"],
                vec!["Dealt", "Add", "Skip", "Maybe", "Remove"]
            ),
            "the deals come first, so the rows under them read as shares, not a sum"
        );
        assert_eq!(
            shape(AS_COMMANDER),
            (vec!["Stat", "Count", "Rate"], vec!["Decks led", "Picks"]),
            "a row's label names its count; the rate sits in its own column"
        );
    }

    #[test]
    fn each_row_has_a_cell_for_every_column_after_its_label() {
        for stats in [None, Some(example()), Some(HttpCardStats::default())] {
            for widget in widgets(stats.as_ref(), true, Some(1_234)) {
                for row in &widget.rows {
                    assert_eq!(
                        row.cells.len().saturating_add(1),
                        widget.heads.len(),
                        "{} / {}",
                        widget.title,
                        row.label
                    );
                }
            }
        }
    }

    #[test]
    fn before_the_stats_arrive_every_figure_is_loading_and_none_is_made_up() {
        for widget in widgets(None, true, Some(1_234)) {
            for row in &widget.rows {
                assert_eq!(row.cells.first(), Some(&Cell::Loading), "{}", row.label);
                assert!(
                    row.cells
                        .iter()
                        .all(|c| matches!(c, Cell::Loading | Cell::Blank)),
                    "{}",
                    row.label
                );
            }
        }
    }

    #[test]
    fn swipe_rates_are_shares_of_the_deals_and_remove_a_share_of_the_adds() {
        let w = widgets(Some(&example()), true, Some(1_234));
        assert_eq!(cells(&w, "In decks"), [figure("2")]);
        assert_eq!(cells(&w, "MVP in decks"), [figure("1")]);
        assert_eq!(cells(&w, "Add"), [figure("30"), figure("60%")]);
        assert_eq!(cells(&w, "Skip"), [figure("15"), figure("30%")]);
        assert_eq!(cells(&w, "Remove"), [figure("3"), figure("10%")]);
        assert_eq!(cells(&w, "Maybe"), [figure("5"), figure("10%")]);
        assert_eq!(cells(&w, "Dealt"), [figure("50"), Cell::Blank]);
        assert_eq!(cells(&w, "Decks led"), [figure("0"), Cell::Blank]);
    }

    #[test]
    fn a_card_nobody_has_swiped_or_picked_shows_zero_and_no_rate() {
        let w = widgets(Some(&example()), true, Some(1_234));
        assert_eq!(cells(&w, "Picks"), [figure("0"), Cell::Blank]);
        let untouched = HttpCardStats {
            in_decks: Some(0),
            mvp_decks: Some(0),
            decks_led: Some(0),
            ..HttpCardStats::default()
        };
        let w = widgets(Some(&untouched), true, Some(1_234));
        assert_eq!(cells(&w, "Add"), [figure("0"), Cell::Blank]);
        assert_eq!(cells(&w, "Dealt"), [figure("0"), Cell::Blank]);
        assert_eq!(cells(&w, "In decks"), [figure("0")]);
        let empties: Vec<Option<&str>> = w.iter().map(|w| w.empty).collect();
        assert_eq!(
            empties,
            [None, Some(NO_SWIPES), Some(NO_COMMANDER_PICKS)],
            "the rank keeps Decks' table"
        );
        let w = widgets(Some(&untouched), true, None);
        assert_eq!(w.first().and_then(|w| w.empty), Some(NO_DECKS));
        let w = widgets(None, true, None);
        assert!(
            w.iter().all(|w| w.empty.is_none()),
            "loading shows the ghost table"
        );
    }

    #[test]
    fn rates_round_to_the_nearest_whole_cap_at_a_hundred_and_counts_take_separators() {
        let stats = HttpCardStats {
            swipes: Some(HttpCardSwipes {
                shown: 1_722,
                added: 1_240,
                skipped: 310,
                maybed: 103,
                removed: 1_300,
            }),
            commander_picks: Some(HttpCommanderPicks {
                shown: 3,
                selected: 2,
            }),
            ..example()
        };
        let w = widgets(Some(&stats), true, Some(1_234));
        assert_eq!(cells(&w, "Add"), [figure("1,240"), figure("72%")]);
        assert_eq!(cells(&w, "Skip"), [figure("310"), figure("18%")]);
        assert_eq!(
            cells(&w, "Maybe"),
            [figure("103"), figure("6%")],
            "5.98 is 6"
        );
        assert_eq!(cells(&w, "Dealt"), [figure("1,722"), Cell::Blank]);
        assert_eq!(
            cells(&w, "Remove"),
            [figure("1,300"), figure("100%")],
            "more removals than adds caps the rate"
        );
        assert_eq!(
            cells(&w, "Picks"),
            [figure("2"), figure("67%")],
            "2 of 3 is 67"
        );
    }

    #[test]
    fn a_count_an_older_server_leaves_out_is_blank_not_zero() {
        let w = widgets(Some(&HttpCardStats::default()), true, Some(1_234));
        assert_eq!(cells(&w, "In decks"), [Cell::Blank]);
        assert_eq!(cells(&w, "Decks led"), [Cell::Blank, Cell::Blank]);
    }

    #[test]
    fn decks_ends_with_the_edhrec_rank_and_a_card_without_one_has_no_row() {
        let labels = |rank| -> Vec<&str> {
            let w = widgets(Some(&example()), false, rank);
            w.first()
                .map_or_else(Vec::new, |d| d.rows.iter().map(|r| r.label).collect())
        };
        assert_eq!(labels(Some(7)), ["In decks", "MVP in decks", EDHREC_RANK]);
        assert_eq!(labels(None), ["In decks", "MVP in decks"]);
        let w = widgets(Some(&example()), true, Some(1_234));
        assert_eq!(cells(&w, EDHREC_RANK), [figure("#1,234")]);
        let w = widgets(None, true, Some(1_234));
        assert_eq!(
            cells(&w, EDHREC_RANK),
            [Cell::Loading],
            "the rank ghosts with the rest of the table while it loads"
        );
    }
}
