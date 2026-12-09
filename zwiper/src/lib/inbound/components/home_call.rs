//! Home's call and suggested commanders, which the app caches above the
//! router so a return to Home shows them at once while the refetch is out.

use uuid::Uuid;
use zwipe_core::http::contracts::suggestions::{HttpCommanderSuggestions, HttpHome};

/// Home's call and suggested commanders as last fetched, kept above the
/// router as `Signal<Option<CachedHome>>`.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedHome {
    /// The user it belongs to; another user's copy is never shown.
    pub user_id: Uuid,
    /// Home's call.
    pub home: Option<HttpHome>,
    /// The suggested commanders.
    pub suggestions: Option<HttpCommanderSuggestions>,
}
