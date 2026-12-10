//! The playstyle summary the app caches above the router for Home's colors
//! bar, and the line the colors show before any deck has a card.

pub(crate) use components::ColorsEmpty;
use uuid::Uuid;
use zwipe_core::http::contracts::suggestions::HttpPlayStyleSummary;

/// The last summary fetched, kept above the router (as
/// `Signal<Option<CachedPlayStyle>>`) so a return to Home shows it at once
/// while the refetch is out.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedPlayStyle {
    /// The user the summary belongs to; another user's copy is never shown.
    pub user_id: Uuid,
    /// What zerver answered.
    pub summary: HttpPlayStyleSummary,
}
