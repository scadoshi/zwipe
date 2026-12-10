# Versioning

- Minor (1.14.0 → 1.15.0): the release adds anything a user can see, however small. One small feature and ten fixes is still a minor.
- Patch (1.14.0 → 1.14.1): only fixes and polish to what already exists.
- Major: a change to what the product is. The owner's call.

At cut time, bump `[workspace.package]` in `Cargo.toml` and move the `UPCOMING` block into a dated const under `changelog/releases/`; the changelog tests check the rest.

On the day the mobile builds are submitted, set `MOBILE_STORE_VERSION` in `zwipe-core/src/content/changelog/mod.rs` to the submitted version. Not when review clears: until the stores release it, phones may still offer the older version.
