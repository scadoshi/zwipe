# CLAUDE.md

The rules for working in this repo. Everything here is enforced somewhere: by CI, by a reviewer, or by a bug we already shipped once.

## Project Overview

Zwipe is a mobile-first Magic: The Gathering deck builder with swipe-based navigation, live on both stores. Full-stack Rust, hexagonal architecture.

- `zwipe-core/`: pure domain types, validation, business rules, and every HTTP contract; see the purity rules below
- `zerver/`: Axum REST API with PostgreSQL, SQLx, JWT auth. Also builds `zervice`, the nightly Scryfall sync
- `zwiper/`: Dioxus app, iOS and Android (web and desktop run for development)
- `zite/`: Dioxus static site at zwipe.net
- `zwipe-client/`: the typed API client. Both zwiper and zite call the API through it
- `components/`: the Magic UI pieces over [orangui](https://github.com/scadoshi/orangui), the generic Dioxus kit it re-exports
- `zwipe-ui/`: the screen logic the clients share (color bars, filter draft, stores, swipe stack, hint copy, timings), with no UI crate, so it builds for mobile, the terminal and wasm32. See `zwipe-ui/README.md`
- Database: ~120k Magic card printings (~39k unique cards) synced nightly from Scryfall

## zwipe-core Purity Rules

**zwipe-core is the shared domain crate. It must stay pure.** These rules are non-negotiable:

- No feature flags. No `#[cfg(feature = "...")]` on anything in this crate.
- No server-only dependencies. No sqlx, anyhow, axum, tokio, argon2, jsonwebtoken, or any crate only the server needs.
- No SQLx derives or annotations. No `#[derive(FromRow)]`, no `#[sqlx(...)]`. Domain types must not know about Postgres.
- No service-layer errors. Error types that wrap `anyhow::Error` (database failures, not-found, etc.) stay in zerver.
- Only truly shared types. If only the server needs it, it stays in zerver.
- No types with `From` impls in zerver's handlers. `ApiError` stays in zerver because its `From<DomainError>` impls would violate the orphan rule if both types were in core. See `architecture/decisions.md`.
- All domain validation and tests live here. Zerver re-exports via `pub use zwipe_core::...`; it adds only server-specific behavior.

**Allowed dependencies:** serde, serde_json, serde_with, thiserror, uuid, chrono, email_address, once_cell, sha2, hex, rand, regex. All of them are crates both frontend and backend legitimately use.

**Database adapter pattern:** Domain types are persisted via `Database*` wrapper structs in zerver's `outbound/sqlx/` layer. Wrappers use primitive fields (`String`, `Vec<String>`, `Json<T>`) that SQLx handles natively, then convert to domain types via `TryFrom`. See `architecture/decisions.md` for full rationale.

## Common Commands

### Backend (zerver)
```bash
cargo run --bin zerver          # Run web server
cargo run --bin zervice         # Run background sync job (Scryfall updates)
cargo test --workspace          # Run all tests
cargo clippy --workspace --all-targets -- -D warnings  # what CI runs
```
All three workflows lint the whole workspace, so a warning in zwiper or zite blocks the zerver and zite deploys too.

### Frontend (zwiper)
```bash
dx serve                        # Web with hot reload (default)
dx serve --platform desktop     # Desktop app
dx serve --platform ios         # iOS (requires Xcode)
dx build --release --platform desktop
```

### Database Setup
```bash
./zcripts/development/setup_macos.sh     # macOS
./zcripts/development/setup_omarchy.sh   # Linux (Arch)
```

### SQLx Offline Mode (run after any query change)
```bash
# Run from workspace root whenever you add/modify a query_scalar!, query!, or query_as!
cargo sqlx prepare --workspace
# Commit the generated .sqlx/ directory; CI builds use it instead of a live DB
```
The workspace-root `.sqlx/` is the ONLY offline-data directory. Never create a crate-local `zerver/.sqlx/` (i.e., never run `cargo sqlx prepare` from inside `zerver/` without `--workspace`): the macros prefer it over the root, and a stale copy shadows correct data (broke the 2026-07-05 deploy; details in `zwipe-context operations/infrastructure/cicd.md`).

## Architecture

### Crate Dependency Graph

```
zwiper ──→ zwipe-client ──→ zwipe-core ←── zerver
zite   ──→ zwipe-client
zwiper ──→ components ←── zite
components ──(git)──→ orangui
portfolio, cairn ──(git)──→ orangui
zwiper ──→ zwipe-ui ──→ zwipe-core
zwipe-ui ──(git)──→ orangui-core
```

zwipe-core owns all shared domain types, including every `Http*` contract (`zwipe-core/src/http/contracts/`) and the route path constants. zerver re-exports them and adds server-specific layers (ports, services, database adapters, HTTP handlers).

- No client depends on zerver. zwiper and zite both take their domain and contract types from zwipe-core, and zerver is the server only.
- components is the Magic half of the UI (card rows and details, oracle text, keyword chips, the changelog, the deck charts, plus `magic.css`). It sits over orangui, the generic kit (themes, panels, nav, charts, the entrance effects), which it takes as a git dependency and re-exports by name: the items zwiper and zite use, listed in `components/src/lib.rs`.
- So both clients import everything as `components::` (`::components::` in a module that has its own `components` submodule), and `cargo update -p orangui` moves the pin.
- The portfolio site and cairn (the counter app) take orangui directly as a git dependency. Nothing outside this repo imports components.
- zwipe-client holds the typed API client and depends on zwipe-core and reqwest only, so it carries no Dioxus and no platform code. Both clients use it; neither builds a request by hand.
- zwipe-ui holds the logic behind the screens that the app, zwiper-web and zwiper-tui share. It depends on zwipe-core and on orangui-core, orangui's Dioxus-free half (number formatting, chart math, toast bands), and never on zwipe-client or a UI crate. Clients fetch, then hand the results in. It also holds a screen model for every screen (`zwipe_ui::screens`, the pattern in `zwipe-context zwipe-ui/screen-models.md`): the app draws all of them, and zwiper-web and zwiper-tui switch over on their own branches.

### Hexagonal (Ports & Adapters) Pattern

All packages follow this structure where applicable:
```
src/lib/
├── domain/           # Pure business logic, newtypes, no external deps
│   └── {entity}/
│       ├── models/   # Entities and value objects
│       └── requests/ # Operation request types + validation errors
├── inbound/          # Entry points (HTTP handlers, UI screens)
│   ├── http/         # Backend: Axum handlers, routes, middleware
│   └── ui/           # Frontend: screens/, components/
└── outbound/         # External systems (database, APIs, platform storage)
    └── sqlx/         # Backend: SQLx repositories (Database* wrappers here)
```

The frontend's API client lives in the `zwipe-client` crate, which both clients call. zwiper's `outbound/` holds what is genuinely platform-bound: session storage, the keyring, crash capture, opening URLs.

### Key Patterns

**Newtypes for type safety**: `Username`, `Quantity`, `DeckName` (core) and `Password` (zerver) enforce validation at construction. IDs are deliberately raw `Uuid` (e.g. `DeckProfile { id: Uuid, user_id: Uuid }`); there is no `UserId` or `DeckId` wrapper. The full inventory and the rules for adding one are in `development/newtypes.md`

**Module structure**: Uses `module/mod.rs` pattern (not monolithic `module.rs` files)

**Session auth**: JWT access tokens (`ACCESS_TOKEN_MINUTES`, default 24h) + rotating refresh tokens (14d each, SHA-256 hashed, max 10 live per user). A login starts a family that rotation carries; a replayed token kills its family, except inside a short reuse window (`REFRESH_REUSE_SECONDS`, default 30) where a racing second presentation gets the same successor; a family ends 30 days after its login

**Card filtering**: Backend uses SQLx QueryBuilder with PostgreSQL jsonb operators (`@>`, `<@`, `?|`). Frontend has modular filter screens synced via Dioxus signals.

## Linting

The workspace `Cargo.toml` carries the scadoshi-rust lint set (clippy `all` and `pedantic`, `missing_docs`, no `unwrap`/`expect`/`panic`/indexing outside tests). Every member opts in with `[lints] workspace = true`. Every lint in the set is enforced, `as_conversions` and `arithmetic_side_effects` included: a cast is a `From`, a handled `TryFrom` or an `#[expect]` with a reason, and arithmetic that can overflow is checked or saturating.

Thresholds and test allowances live in `clippy.toml` (zwiper has its own copy). Above 7 arguments, refactor to a builder.

A suppression is `#[expect(lint, reason = "...")]` on the narrowest item, never `#[allow]`, so a stale one fails the build. A public function that returns `Result` documents its failures under `# Errors`.

## Environment Files

Backend (`zerver/.env`): `DATABASE_URL`, `JWT_SECRET`, `BIND_ADDRESS`, `ALLOWED_ORIGINS`, `RESEND_API_KEY`, `RESEND_EMAIL_FROM`, `LOG_DIR`. Optional with defaults: `HEALTHCHECK_PING_URL`, `MIN_CLIENT_VERSION`, `ACCESS_TOKEN_MINUTES`, `REFRESH_REUSE_SECONDS`, `WEB_BASE_URL`, `SUPPORT_EMAIL_ADDRESS`, `API_BASE_URL`. Optional, off when unset: `EMAIL_UNSUBSCRIBE_SECRET` (outreach unsubscribe links) and `FEEDBACK_REPLY_TO` (zerver-admin feedback-ask). `zerver/src/lib/config.rs` is the authority.

Frontend (`zwiper/.env`): `BACKEND_URL`, `RUST_LOG`, `RUST_BACKTRACE`

## Commit Guidelines

- Concise, one-line messages (multi-line only when many changes)
- Group related files logically
- No emojis
- Use `git diff` to understand changes before committing
- **Never** include AI-agent signatures in your commits. No `Co-Authored-By`, no "Generated with", no session links, whatever a tool default suggests.

## Changelog Entries

One phrase per entry saying what changed: no period at the end, no examples, no second sentence explaining why. The full rule is `development/changelog_guidelines.md`, and tests in `zwipe-core/src/content/changelog/tests.rs` fail the build on a period or an example. The store text is written from those entries per `development/release_notes_guidelines.md`.

## Comments

A comment says what the code does, in the present tense, and only when the code does not say it itself. No history, no "without this", no restating the name. The full rules with examples are in `development/comment_guidelines.md`.

## Markdown Conventions

- Do not hard-wrap prose. One paragraph is one line; one bullet is one line. Let the editor or viewer soft-wrap it. Manual line breaks make every later edit a reflow.
- Code fences, tables and indented blocks keep their own formatting.
- No em dashes.

## Context Directory

```
context/
├── CLAUDE.md               # this file
├── architecture/           # why things are built the way they are
└── development/            # coding standards (commits, comments, changelog, release notes, docs, newtypes, dioxus, API evolution)
```

This repo is code-only. Plans, issues, the progress log and backlog, QA notes, operations (building, deploying, store submissions, hosting, runbooks) and the archive live in the private `zwipe-context` repo, checked out beside zwipe, at its top level: `zwipe-context plans/`, `zwipe-context issues/`, `zwipe-context operations/`, the progress log at `zwipe-context progress/log.md` and so on, with zwiper-web's and zwipe-ui's notes under `zwipe-context zwiper-web/` and `zwipe-context zwipe-ui/`. Marketing, product ideas and business strategy live there too: `marketing/`, `ideas/`, `business/` and `video-factory/`. Docs here name its files as `zwipe-context <path>`, without a link. Code comments never refer to docs at all; see `development/comment_guidelines.md`.
