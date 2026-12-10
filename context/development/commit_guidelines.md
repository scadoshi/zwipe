# Commit Guidelines

- One concise line; more only when the commit holds many changes. Group related files.
- No emojis, and never an AI signature: no `Co-Authored-By`, no "Generated with".
- A push to `main` deploys production, migrations included. Confirm with the owner first.
- Before pushing, run what `.github/workflows/test.yml` runs. Format with `cargo +nightly fmt`: stable rustfmt skips the repo's unstable import rules, and CI fails on them.
- After changing a `query!`, `query_as!` or `query_scalar!` macro, run `cargo sqlx prepare --workspace` from the root and commit `.sqlx/`.
