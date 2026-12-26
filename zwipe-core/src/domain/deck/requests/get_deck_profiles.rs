//! Get multiple deck profiles operation (list user's decks).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Lists a user's deck profiles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetDeckProfiles {
    /// User whose decks to list.
    pub user_id: Uuid,
}

impl GetDeckProfiles {
    /// Creates a request for `user_id`'s decks.
    #[must_use]
    pub fn new(user_id: Uuid) -> Self {
        Self { user_id }
    }
}
