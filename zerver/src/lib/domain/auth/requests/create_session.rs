//! What starting a session returns and how it fails, for login, registration and refresh.

use thiserror::Error;
use uuid::Uuid;
use zwipe_core::domain::auth::models::refresh_token::RefreshToken;

use crate::domain::auth::models::access_token::InvalidJwt;
use crate::domain::auth::requests::enforce_session_maximum::EnforceSessionMaximumError;
use crate::domain::user::models::get_user::GetUserError;

/// Errors that can occur during session creation.
///
/// Session creation involves multiple operations: fetching the user, enforcing
/// session limits, generating tokens, and storing the refresh token. Each can fail.
#[derive(Debug, Error)]
pub enum CreateSessionError {
    /// Database operation failed (token storage, user fetch).
    #[error(transparent)]
    Database(anyhow::Error),

    /// Failed to enforce maximum session limit (couldn't delete oldest session).
    #[error(transparent)]
    EnforceSessionMaximumError(#[from] EnforceSessionMaximumError),

    /// User not found or database error fetching user.
    #[error(transparent)]
    GetUserError(#[from] GetUserError),

    /// Failed to generate JWT access token.
    #[error(transparent)]
    InvalidJwt(#[from] InvalidJwt),
}

/// The refresh token a login or registration mints, with the family it
/// starts.
#[derive(Debug, Clone, PartialEq)]
pub struct IssuedRefreshToken {
    /// The new refresh token.
    pub refresh_token: RefreshToken,
    /// The family the token starts, which every rotation of it carries.
    pub family_id: Uuid,
}
