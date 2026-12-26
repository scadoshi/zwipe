//! User profile retrieval request type.

use uuid::Uuid;

/// Request to fetch a user profile by ID.
///
/// # Example
///
/// ```rust,ignore
/// use zwipe_core::domain::user::get_user::GetUser;
/// use uuid::Uuid;
///
/// let request = GetUser::from(user_id);
/// ```
#[derive(Debug, Clone)]
pub struct GetUser {
    /// The unique identifier of the user to fetch.
    pub user_id: Uuid,
}

impl From<Uuid> for GetUser {
    fn from(value: Uuid) -> Self {
        Self { user_id: value }
    }
}
