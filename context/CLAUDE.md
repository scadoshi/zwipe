# CLAUDE.md

Zwipe is a mobile-first Magic: The Gathering deck builder, live on both stores and at app.zwipe.net. It is full-stack Rust in a hexagonal layout; the crates are the members in `Cargo.toml`, and `cargo tree` shows how they depend on each other.

Most rules here are enforced by code, not prose: the clippy set in `Cargo.toml`, the `guards` crate (crate edges, layering, copy, comments, docs) and the changelog tests. When one fails, its message says what to fix. This file and `context/` hold only what a check can't catch.

## Working rules

- A type goes in zwipe-core only if a client uses it. Anything only the server needs stays in zerver.
- Run `cargo sqlx prepare --workspace` from the repo root after changing a query macro, and commit `.sqlx/`. Never from inside `zerver/`: a crate-local `.sqlx/` shadows the root copy and once broke a deploy.
- `zerver/src/lib/config.rs` is the authority on environment variables.
- Markdown: one paragraph or bullet per line, no hard wraps. Code fences and tables keep their own formatting.
- Describe progress plainly ("working", "needs work"), never "perfect" or "flawless".

## When to open which doc

- `development/commit_guidelines.md`: before committing or pushing. A push to `main` deploys production.
- `development/api_evolution.md`: before changing anything that crosses the wire.
- `development/changelog_guidelines.md`, `release_notes_guidelines.md`, `versioning.md`: writing changelog entries, store notes, or cutting a version.
- `development/comment_guidelines.md`: writing comments or docs.
- `development/ui_text_conventions.md`, `ui_grammar.md`, `skeletons.md`: any UI copy, new element or loading state.
- `development/theme_guidelines.md`: adding or changing a theme.
- `development/newtypes.md`: before adding a newtype or proposing ID wrappers.
- `development/dioxus.md`: Dioxus 0.7 and the signal borrow that panics at runtime.
- `architecture/decisions.md`: why zwipe-core, `ApiError`, concrete services, `TtlSlot` and the flat command zone are the way they are.
- `architecture/content_delivery.md`: whether new content is compiled into a binary or served.

Plans, issues, operations (builds, deploys, store submissions, hosting), marketing and the progress log live in the private `zwipe-context` repo, checked out beside this one. Docs here name its files as `zwipe-context <path>`; code comments never refer to docs.
