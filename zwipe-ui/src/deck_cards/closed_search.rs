//! The Quick add search a pick closed, kept so a refused add can show it again.

use uuid::Uuid;
use zwipe_core::domain::card::Card;

/// Quick add's text and results as they stood when a pick closed them.
///
/// The screen drops it once the box is typed in or cleared, so a late refusal never replaces a
/// newer search.
#[derive(Debug, Clone, PartialEq)]
pub struct ClosedSearch {
    /// The picked result's printing.
    picked: Uuid,
    query: String,
    results: Vec<Card>,
}

impl ClosedSearch {
    /// The search for `query` that picking `card` from `results` closes.
    #[must_use]
    pub fn new(card: &Card, query: String, results: Vec<Card>) -> Self {
        Self {
            picked: card.scryfall_data.id,
            query,
            results,
        }
    }

    /// Takes the text and results out of `held` when the pick of `picked` closed them. A later
    /// pick's search stays held.
    #[must_use]
    pub fn reopen(held: &mut Option<Self>, picked: Uuid) -> Option<(String, Vec<Card>)> {
        held.take_if(|closed| closed.picked == picked)
            .map(|closed| (closed.query, closed.results))
    }
}
