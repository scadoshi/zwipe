//! The Sets page: the set catalog, newest first, grouped by release year.
//!
//! The page opens on the newest year, with any year still previewing above it, so it starts short. Each picked year shows as a chip whose × takes it off; the Year chip opens a popout of every year, newest first, whose chips toggle. With no year picked the page shows every year. The search at the top lists the sets whose name or code holds its text, from every year.
//!
//! A set still to be released sits at the top of its year with the [`PREVIEWS`] badge, since the catalog lists sets newest first and a previewing set's date is still ahead. Each row is the set's symbol, name, release date and card count, and opens the set's page. The page is public: the catalog needs no session.
//!
//! The catalog is the client's app-wide cache, so the model holds no copy: the client hands its state into [`State::body`] as a [`Catalog`], and a failure with nothing cached draws in place of the list with Retry.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::mem;

use chrono::Datelike;
use uuid::Uuid;
use zwipe_core::domain::card::set_catalog::CatalogSet;

use crate::guides::{encode, pairs};
use crate::stores::catalog;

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

/// The Year control's label, and the picker's title.
pub const YEARS_TITLE: &str = "Year";

/// The choice that shows every year.
pub const ALL_YEARS: &str = "All years";

/// The search's placeholder.
pub const SEARCH_PLACEHOLDER: &str = "Set name or code";

/// The line when the search matches no set.
pub const NO_MATCH: &str = "No sets match";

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
        match cache.set_catalog.answer() {
            Some(Some(sets)) => Self::Loaded(sets),
            Some(None) => Self::Failed,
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
    /// The picked years and the picker's choices.
    Years(Listing),
}

/// The loaded page: the years it shows and what its Year popout offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// The years drawn, newest first: the picked ones, or with a search every year holding a match. Empty only when a search matches nothing.
    pub years: Vec<Year>,
    /// The picked years as their chips show, newest first; empty when every year shows.
    pub picked: Vec<String>,
    /// Every year, newest first, for the popout's chips.
    pub choices: Vec<YearChoice>,
    /// Whether a search is narrowing the page, which then spans every year.
    pub searching: bool,
}

/// One year chip in the popout.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct YearChoice {
    /// The year, or [`UNDATED`]; what [`Action::PickYear`] takes.
    pub heading: String,
    /// Whether the page shows it.
    pub picked: bool,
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
    /// Retry after a failure.
    Retry,
    /// A row tapped: the set with this code.
    Open(String),
    /// A year's header tapped: folds it shut, or opens it again.
    Toggle(String),
    /// A year chip tapped: adds the year to the page, or takes it off.
    PickYear(String),
    /// [`ALL_YEARS`] tapped: the page shows every year.
    AllYears,
}

/// What an action asks the client to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Fetches the set catalog unless it is fresh or a fetch is out.
    EnsureCatalog,
    /// Goes to this screen.
    Navigate(Destination),
}

/// Which years the page shows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Picked {
    /// The newest year, with any year previewing above it, each year here toggled against that: the page's opening, and the picks made from it.
    Newest(BTreeSet<String>),
    /// Every year.
    All,
    /// These years, never empty.
    Years(BTreeSet<String>),
}

impl Default for Picked {
    fn default() -> Self {
        Self::Newest(BTreeSet::new())
    }
}

/// The Sets page: which years show and which are folded. The catalog is the client's.
#[derive(Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct State {
    folded: BTreeSet<String>,
    picked: Picked,
}

impl State {
    /// The page as it first draws, every year open.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The page's choices as plain parts, for a client that keeps them across a reload: the folded years, which years show
    /// (`"newest"`, `"all"` or `"years"`) and the years that choice names.
    #[must_use]
    pub fn parts(&self) -> (Vec<String>, String, Vec<String>) {
        let (kind, years) = match &self.picked {
            Picked::Newest(years) => ("newest", years),
            Picked::All => ("all", &BTreeSet::new()),
            Picked::Years(years) => ("years", years),
        };
        (
            self.folded.iter().cloned().collect(),
            kind.to_owned(),
            years.iter().cloned().collect(),
        )
    }

    /// The page as [`State::parts`] left it, `None` when the kind is not one of its own.
    #[must_use]
    pub fn from_parts((folded, kind, years): (Vec<String>, String, Vec<String>)) -> Option<Self> {
        let years: BTreeSet<String> = years.into_iter().collect();
        let picked = match kind.as_str() {
            "newest" => Picked::Newest(years),
            "all" => Picked::All,
            "years" if !years.is_empty() => Picked::Years(years),
            _ => return None,
        };
        Some(Self {
            folded: folded.into_iter().collect(),
            picked,
        })
    }

    /// The page's choices and its `search` as the query its address carries, with its `?`, or nothing for the page as it opens.
    #[must_use]
    pub fn to_search(&self, search: &str) -> String {
        let (folded, kind, years) = self.parts();
        let mut parts = Vec::new();
        if self.picked != Picked::default() {
            parts.push(format!("show={}", [vec![kind], years].concat().join(".")));
        }
        if !folded.is_empty() {
            parts.push(format!("folded={}", folded.join(".")));
        }
        if !search.is_empty() {
            parts.push(format!("q={}", encode(search)));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("?{}", parts.join("&"))
        }
    }

    /// The page and its search as [`State::to_search`] wrote them in `route`, a path with its query. What doesn't read is left as the page opens.
    #[must_use]
    pub fn from_route(route: &str) -> (Self, String) {
        let route = route.split('#').next().unwrap_or_default();
        let (_, query) = route.split_once('?').unwrap_or_default();
        let (mut folded, mut picked, mut search) = Default::default();
        for (name, value) in pairs(query) {
            match name {
                "show" => picked = value,
                "folded" => folded = value,
                "q" => search = value,
                _ => {}
            }
        }
        let list = |text: &str| -> Vec<String> {
            let words = text.split('.').filter(|word| !word.is_empty());
            words.map(str::to_owned).collect()
        };
        let (kind, years) = picked.split_once('.').unwrap_or((&picked, ""));
        let kind = if kind.is_empty() { "newest" } else { kind };
        let state = Self::from_parts((list(&folded), kind.to_owned(), list(years)));
        (state.unwrap_or_default(), search)
    }

    /// Applies `action` and returns what the client must do, in order.
    #[must_use = "the client performs the effects"]
    pub fn update(&mut self, action: Action) -> Vec<Effect> {
        match action {
            Action::Load | Action::Retry => vec![Effect::EnsureCatalog],
            Action::Open(code) => vec![Effect::Navigate(Destination::Set(code))],
            Action::Toggle(heading) => {
                if !self.folded.remove(&heading) {
                    self.folded.insert(heading);
                }
                Vec::new()
            }
            Action::PickYear(heading) => {
                self.picked = match mem::take(&mut self.picked) {
                    Picked::Newest(toggled) => Picked::Newest(toggle(toggled, heading)),
                    Picked::All => Picked::Years(BTreeSet::from([heading])),
                    Picked::Years(years) => {
                        let years = toggle(years, heading);
                        if years.is_empty() {
                            Picked::All
                        } else {
                            Picked::Years(years)
                        }
                    }
                };
                Vec::new()
            }
            Action::AllYears => {
                self.picked = Picked::All;
                Vec::new()
            }
        }
    }

    /// What draws under the header for the catalog as the client holds it, with the picker's `search`.
    #[must_use]
    pub fn body(&self, catalog: Catalog<'_>, search: &str) -> Body {
        match catalog {
            Catalog::Loading => Body::Loading,
            Catalog::Failed => Body::Failed(LOAD_FAILED),
            Catalog::Loaded([]) => Body::Empty(EMPTY),
            Catalog::Loaded(sets) => Body::Years(self.listing(sets, search.trim())),
        }
    }

    /// The loaded page for `sets`: the picked years, or every set matching `search`.
    fn listing(&self, sets: &[CatalogSet], search: &str) -> Listing {
        let all_years = years(sets, &self.folded);
        let shown: BTreeSet<String> = match &self.picked {
            Picked::Newest(toggled) => newest(&all_years)
                .symmetric_difference(toggled)
                .cloned()
                .collect(),
            Picked::All => BTreeSet::new(),
            Picked::Years(years) => years.clone(),
        };
        let mut choices: Vec<YearChoice> = Vec::new();
        for year in &all_years {
            if !choices.iter().any(|c| c.heading == year.heading) {
                choices.push(YearChoice {
                    heading: year.heading.clone(),
                    picked: shown.contains(&year.heading),
                });
            }
        }
        let picked = choices
            .iter()
            .filter(|c| c.picked)
            .map(|c| c.heading.clone())
            .collect();
        let years = if search.is_empty() {
            all_years
                .into_iter()
                .filter(|year| shown.is_empty() || shown.contains(&year.heading))
                .collect()
        } else {
            let needle = search.to_lowercase();
            let found: Vec<CatalogSet> = sets
                .iter()
                .filter(|set| {
                    set.name.to_lowercase().contains(&needle)
                        || set.code.to_lowercase().contains(&needle)
                })
                .cloned()
                .collect();
            years(&found, &self.folded)
        };
        Listing {
            years,
            picked,
            choices,
            searching: !search.is_empty(),
        }
    }
}

/// `set` with `heading` taken out, or put in when it wasn't there.
fn toggle(mut set: BTreeSet<String>, heading: String) -> BTreeSet<String> {
    if !set.remove(&heading) {
        set.insert(heading);
    }
    set
}

/// The years the page opens on: every year down to the first with a released set.
fn newest(years: &[Year]) -> BTreeSet<String> {
    let mut newest = BTreeSet::new();
    for year in years {
        newest.insert(year.heading.clone());
        if year.rows.iter().any(|row| !row.previewing) {
            break;
        }
    }
    newest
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
/// The row the Sets page draws for `set`, which the set page shows its facts from.
pub(crate) fn row(set: &CatalogSet) -> Row {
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

/// A set row's name for the keyboard cursor, which names the rows it walks by UUID: the code's
/// bytes in the UUID's sixteen, zero-padded, so no two codes share one. A code longer than sixteen
/// bytes (Scryfall's run to six) has none, and its row is no stop.
#[must_use]
pub fn stop_id(code: &str) -> Option<Uuid> {
    let mut bytes = [0u8; 16];
    bytes
        .get_mut(..code.len())?
        .copy_from_slice(code.as_bytes());
    Some(Uuid::from_bytes(bytes))
}

/// `shown` of the set's `total` cards: "1 of 87 cards".
#[must_use]
pub fn count_of(shown: usize, total: u32) -> String {
    format!("{shown} of {total} cards")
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
