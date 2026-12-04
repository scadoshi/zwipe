# Versioning

Owner convention, decided 2026-08-11, made plain 2026-10-23. Version numbers should read the way most people read them: the middle number goes up when there is something new, the last number when there are only fixes.

- Minor bump (1.13.0 → 1.14.0): the release adds anything a user can see, however small. A new screen and an extra detail on an existing row both count.
- Patch bump (1.14.0 → 1.14.1): the release only fixes or polishes things that already exist (bugs, copy, spacing, color). Nothing new to point at.
- Major bump: reserved for a change to what the product is. That is the owner's call when it comes.

If a release has one small feature and ten fixes, it is a minor. The question is only whether there is anything new.

The changelog no longer shapes the numbers. zite's and the app's Changelog group releases by the month they shipped, so a busy minor line or a long run of patches makes no difference to how the page reads.

History note: numbers through 1.13.0 were chosen under older rules (feature-carrying patches before 1.8.0, then minor bumps sized to keep the per-minor-line changelog tabs balanced). They are not renumbered. The plain rule applies from 1.14.0.

## At cut time

- Bump the version in the workspace `Cargo.toml` (`[workspace.package]`).
- Move the changelog block out of `UPCOMING` (`zwipe-core/src/content/changelog/upcoming.rs`) into a dated const in its minor's file under `changelog/releases/` (`V1_28_0` in `v1_28.rs`, newest first; a new minor gets a new file listed in `releases/mod.rs`), and add it to the top of `RELEASES` in `changelog/mod.rs`. A test fails the build if a const is left out of `RELEASES`.
- iOS build numbers and Android versionCodes increment on their own per upload (see the submission `history.md` files).

## At store submission

- On the day the mobile builds are submitted to the App Store and Play, set `MOBILE_STORE_VERSION` in `zwipe-core/src/content/changelog/mod.rs` to the submitted version, in a PR to release. The changelog marks that release Mobile, and a newer one Web.
- Set it on submission day, not when review clears: until Apple and Google release it, a phone may still offer the version before. The publish steps for each store say the same (iOS (`zwipe-context operations/ios/app-store/submission/publish.md`), Android (`zwipe-context operations/android/play-store/submission/publish.md`)).
