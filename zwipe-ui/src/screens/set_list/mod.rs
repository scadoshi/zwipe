//! The Sets page: every set in the set catalog, newest first, grouped by release year.
//!
//! A set still to be released sits at the top of its year with the [`PREVIEWS`] badge, since the catalog lists sets newest first and a previewing set's date is still ahead. Each row is the set's symbol, name, release date and card count, and opens the set's page. The page is public: the catalog needs no session.
//!
//! The catalog is the client's app-wide cache, so the model holds no copy: the client hands its state into [`State::body`] as a [`Catalog`], and reports a failure with nothing cached as [`Action::CatalogFailed`].

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use chrono::Datelike;
use zwipe_core::domain::card::set_catalog::CatalogSet;

use crate::stores::catalog;
use crate::toast::{Toast, ToastKind};

/// The page's title, and the nav glyph's label.
pub const TITLE: &str = "Sets";

/// The badge on a set still to be released.
pub const PREVIEWS: &str = "Previews";

/// The line in place of the list when the catalog failed, beside Retry.
pub const LOAD_FAILED: &str = "Couldn't load sets";

/// The line when the catalog holds no set.
pub const EMPTY: &str = "No sets yet";

/// The heading over sets with no release date.
pub const UNDATED: &str = "Undated";

/// Where an action sends the user. The client maps each to its own route.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Destination {
    /// The set's page, by its code.
    Set(String),
}

/// What the client's set catalog holds as it draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Catalog<'sets> {
    /// No sets yet; the fetch is out.
    Loading,
    /// The fetch failed and nothing is cached.
    Failed,
    /// The sets, fresh or stale, in the catalog's order.
    Loaded(&'sets [CatalogSet]),
}

impl<'sets> From<&'sets catalog::Catalog> for Catalog<'sets> {
    fn from(cache: &'sets catalog::Catalog) -> Self {
        match cache.set_catalog.ready() {
            Some(sets) => Self::Loaded(sets),
            None if cache.set_catalog.is_failed() => Self::Failed,
            None => Self::Loading,
        }
    }
}

/// What the page draws below its header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// The catalog is loading: the headings and rows ghost.
    Loading,
    /// The catalog failed: [`LOAD_FAILED`] with Retry.
    Failed(&'static str),
    /// The catalog holds no set: [`EMPTY`].
    Empty(&'static str),
    /// The years, newest first, never empty.
    Years(Vec<Year>),
}

/// One release year's sets.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Year {
    /// The heading: the year, or [`UNDATED`]; what [`Action::Toggle`] takes.
    pub heading: String,
    /// Whether the year shows its rows; every year does until folded.
    pub expanded: bool,
    /// The year's sets in the catalog's order, never empty.
    pub rows: Vec<Row>,
}

/// One set's row.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Row {
    /// The set's code, lowercase, which [`Action::Open`] takes.
    pub code: String,
    /// The set's code as the row prints it, uppercase.
    pub code_label: String,
    /// The set's name.
    pub name: String,
    /// The release date, `Sep 27, 2024`, when the catalog knows it.
    pub date: Option<String>,
    /// The card count, `286 cards`.
    pub count: String,
    /// The set symbol's SVG.
    pub icon_svg_uri: String,
    /// Whether the set is still to be released, so the row carries [`PREVIEWS`].
    pub previewing: bool,
}

/// What a user does on the page, and what the client reports about its catalog.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Action {
    /// Opens the page: makes sure the catalog is warm.
    Load,
    /// The client's catalog settled as failed with nothing cached while the page is up.
    CatalogFailed,
    /// Retry after a failure.
    Retry,
    /// A row tapped: the set with this code.
    Open(String),
    /// A year's header tapped: folds it shut, or opens it again.
    Toggle(String),
}

/// What an action asks the client to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Fetches the set catalog unless it is fresh or a fetch is out. The client reports a failure with nothing cached as [`Action::CatalogFailed`].
    EnsureCatalog,
    /// Goes to this screen.
    Navigate(Destination),
    /// Raises this toast.
    Toast(Toast),
}

/// The Sets page: which years are folded. The catalog is the client's.
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct State {
    folded: BTreeSet<String>,
}

impl State {
    /// The page as it first draws, every year open.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `action` and returns what the client must do, in order.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load | Action::Retry => vec![Effect::EnsureCatalog],
            Action::CatalogFailed => {
                vec![Effect::Toast(Toast::quick(ToastKind::Error, LOAD_FAILED))]
            }
            Action::Open(code) => vec![Effect::Navigate(Destination::Set(code))],
            Action::Toggle(heading) => {
                if !self.folded.remove(&heading) {
                    self.folded.insert(heading);
                }
                Vec::new()
            }
        }
    }

    /// What draws under the header for the catalog as the client holds it.
    #[must_use]
    pub fn body(&self, catalog: Catalog<'_>) -> Body {
        match catalog {
            Catalog::Loading => Body::Loading,
            Catalog::Failed => Body::Failed(LOAD_FAILED),
            Catalog::Loaded([]) => Body::Empty(EMPTY),
            Catalog::Loaded(sets) => Body::Years(years(sets, &self.folded)),
        }
    }
}

/// `sets` grouped by release year in the catalog's order. A year that comes back after another starts a group of its own only when it differs from the group before, so the catalog's order always holds.
fn years(sets: &[CatalogSet], folded: &BTreeSet<String>) -> Vec<Year> {
    let mut years: Vec<Year> = Vec::new();
    for set in sets {
        let heading = set
            .released_at
            .map_or_else(|| UNDATED.to_owned(), |date| date.year().to_string());
        let row = row(set);
        match years.last_mut() {
            Some(year) if year.heading == heading => year.rows.push(row),
            Some(_) | None => years.push(Year {
                expanded: !folded.contains(&heading),
                heading,
                rows: vec![row],
            }),
        }
    }
    years
}

/// One set's row.
fn row(set: &CatalogSet) -> Row {
    Row {
        code: set.code.clone(),
        code_label: set.code.to_uppercase(),
        name: set.name.clone(),
        date: set
            .released_at
            .map(|date| date.format("%b %-d, %Y").to_string()),
        count: card_count(set.card_count),
        icon_svg_uri: set.icon_svg_uri.clone(),
        previewing: set.previewing,
    }
}

/// `n` cards, `1 card` for one.
#[must_use]
pub fn card_count(n: u32) -> String {
    if n == 1 {
        "1 card".to_owned()
    } else {
        format!("{n} cards")
    }
}
