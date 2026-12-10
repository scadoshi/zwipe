# Contributing

This repo is the code and the docs that describe it (`context/architecture/`, `context/development/`). Plans, issues, QA notes and operations docs (server setup, deploys, store builds) live in the maintainers' private `zwipe-context` repo; the paths below that start with `zwipe-context` name them for maintainers.

## Prerequisites

- Rust (stable)
- PostgreSQL
- [Dioxus CLI](https://dioxuslabs.com/learn/0.7/getting_started) (`cargo install dioxus-cli --version 0.7.10 --locked`); project is on Dioxus 0.7
- iOS: Xcode + `ios-deploy` (`brew install ios-deploy`)
- Android: Android Studio (SDK + NDK), with `JAVA_HOME` on JDK 21; maintainers: `zwipe-context operations/android/setup.md`

## Setup

```bash
# macOS
./zcripts/development/setup_macos.sh

# Runs the backend
cargo run --bin zerver

# Runs the frontend (web)
cd zwiper && dx serve
```

## Environment

```
zerver/.env   # see zerver/.env.example; zerver/src/lib/config.rs is the authority
zwiper/.env   # BACKEND_URL, RUST_LOG, RUST_BACKTRACE
```

Copy `.env.example` if present, or refer to `zwipe-context operations/infrastructure/server.md`.

## Project Structure

The crates are the `members` in the root `Cargo.toml`: `zwipe-core` (shared domain types, validation and HTTP contracts), `zerver` (the Axum API and the nightly Scryfall sync), `zwiper` (the iOS and Android app), `zwiper-web` (the web app at app.zwipe.net), `zite` (the static site at zwipe.net, on Cloudflare Pages), `zwipe-client` (the typed API client), `zwipe-ui` (screen logic shared by the app and web, with no UI crate), `components` (the shared Dioxus UI over orangui) and `guards` (tests that check the repo's structure and copy rules).

The backend is hexagonal: `domain/` in the middle, `inbound/` and `outbound/` as adapters. zwipe-core stays pure (no feature flags, no server-only dependencies), and no client depends on zerver. The `guards` tests fail if either slips.

## Making Changes

### If you change a SQL query

SQLx macros (`query!`, `query_scalar!`, `query_as!`) are verified at compile time. After modifying any query, regenerate the offline cache from the workspace root:

```bash
cargo sqlx prepare --workspace
```

Commit the updated `.sqlx/` directory alongside your changes. CI builds use this cache instead of a live database.

### Tests

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

### Commits

- Concise one-line messages
- Group related files logically
- No emojis, no AI signatures

## Deployment

See `zwipe-context operations/infrastructure/server.md` for server setup and `zwipe-context operations/ios/` for iOS builds (and `zwipe-context operations/android/setup.md` for Android).
