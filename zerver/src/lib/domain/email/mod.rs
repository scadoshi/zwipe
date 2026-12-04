//! Email domain: outbound port and shared models for sending email.

/// The look every email shares.
pub mod layout;
/// Email data models.
pub mod models;
/// [`EmailSender`](ports::EmailSender) outbound port.
pub mod ports;
