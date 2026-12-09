//! User profile API client operations.
//!
//! Methods for user account management:
//! fetching user data and updating credentials.

/// Change user email endpoint.
pub mod change_email;
/// Change user password endpoint.
pub mod change_password;
/// Change username endpoint.
pub mod change_username;
/// Commander maybeboard endpoints (per-user "maybe this commander" list).
pub mod commander_maybeboard;
/// Delete user account endpoint.
pub mod delete_user;
/// Fetch user profile endpoint.
pub mod fetch_user;
/// Home's one call, answered from a fixture until it is served.
pub mod home;
/// Mark one-time UI hint shown endpoint.
pub mod mark_hint_shown;
/// User settings endpoints.
pub mod settings;
