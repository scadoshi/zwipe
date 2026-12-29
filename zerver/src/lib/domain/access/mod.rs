//! Feature access: which account holds which feature.
//!
//! A feature the server hands out account by account is named in
//! [`Feature`](models::Feature), and a [`Grant`](models::Grant) says one account holds it, who
//! gave it and until when. `zerver-admin` gives and takes grants; the feature's own domain asks
//! [`AccessService`](ports::AccessService) whether the caller holds a live one.

pub mod models;
pub mod ports;
pub mod services;
