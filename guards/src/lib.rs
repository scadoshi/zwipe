//! Source-reading checks for the rules clippy can't see: crate edges and
//! layering, UI copy, comments and docs.
//!
//! The library walks the repo, splits Rust source into code, comments and
//! literals with rustc's own lexer, and turns rule breaks into a report.
//! Every check is a test under `tests/` that fails with each offender as
//! `path:line` and the rule in one sentence, so the message alone says what
//! to fix. Run them with `cargo nextest run -p guards`.

mod hit;
mod repo;
mod source;
mod violation;

pub use hit::{Hit, matches, matches_in};
pub use repo::{ManifestError, ReadError, SourceFile, files, manifest, members, read, root};
pub use source::{Kind, Source, Span, line_of};
pub use violation::{Violation, clean, known, none};
