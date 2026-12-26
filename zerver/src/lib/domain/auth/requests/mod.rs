//! Authentication request types.
//!
//! This module contains all request/response types for authentication operations.
//! Entities and value objects live in the sibling [`models`](crate::domain::auth::models) module.
//!
//! # Module Organization
//!
//! - [`authenticate_user`]: User login requests and responses
//! - [`cancel_email_change`]: Drop a pending email change
//! - [`check_reset_token`]: Whether a password reset token is still live
//! - [`change_email`]: Email change requests with password verification
//! - [`change_password`]: Password change requests with current password verification
//! - [`change_username`]: Username change requests with password verification
//! - [`confirm_email_change`]: Switch to a pending email from its link
//! - [`create_session`]: The refresh token a new session gets, and how starting one fails
//! - [`delete_user`]: Account deletion requests with password verification
//! - [`enforce_session_maximum`]: Enforce max session limit per user
//! - [`refresh_session`]: Exchange refresh token for new access token
//! - [`register_user`]: New user registration requests
//! - [`request_password_reset`]: Password reset initiation
//! - [`resend_email_change`]: A fresh link for a pending email change
//! - [`reset_password`]: Password reset completion
//! - [`revoke_sessions`]: Delete all user sessions (logout)
//! - [`verify_email`]: Email verification

pub mod admin_change_email;
pub mod authenticate_user;
pub mod cancel_email_change;
pub mod change_email;
pub mod change_password;
pub mod change_username;
pub mod check_reset_token;
pub mod confirm_email_change;
pub mod create_session;
pub mod delete_user;
pub mod enforce_session_maximum;
pub mod refresh_session;
pub mod register_user;
pub mod request_password_reset;
pub mod resend_email_change;
pub mod reset_password;
pub mod revoke_sessions;
pub mod verify_email;
