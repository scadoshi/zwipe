//! Source-reading checks for the rules clippy can't see: crate edges and
//! layering, UI copy, comments and docs.
//!
//! The crate has no code of its own. Every check is a test under `tests/`
//! that reads the repo's files and fails with each offender as `path:line`
//! and the rule in one sentence, so the message alone says what to fix.
//! Run them with `cargo nextest run -p guards`.
