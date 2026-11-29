## Summary

<!-- Describe what this pull request changes and why. -->

## Related Issue

<!-- Link any related issue, e.g. Fixes #123 -->

## Type of Change

- [ ] Bug fix (`fix:`)
- [ ] New feature (`feat:`)
- [ ] Performance improvement (`perf:`)
- [ ] Security or privacy improvement (`security:`)
- [ ] UI / UX improvement
- [ ] Wayland / X11 or Linux compatibility
- [ ] Packaging (`packaging/` RPM or DEB)
- [ ] Documentation or tests (`docs:` / `test:`)
- [ ] Database schema / migration (`src/storage/`)

## Target Branch Confirmation (Required)

> **Warning:** Pull requests targeting `main` from external contributors will not be accepted. Please change the base branch to `test`.

- [ ] I confirm this pull request targets **`test`** (or is a maintainer-only `test` -> `main` release promotion).

## Implementation Details

<!-- Summarize modified modules (`src/ui/`, `src/app/`, `src/clipboard/`, `src/storage/`, `src/system/`, `packaging/`) and design choices. -->

## Tests Performed

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --all-targets --all-features -- -D warnings`
- [ ] `cargo test --all-targets`
- [ ] `cargo check --all-targets`
- [ ] Packaging check (`./packaging/build-rpm.sh` and/or `./packaging/build-deb.sh`), if packaging files changed

<!-- Paste test commands run, Wayland/X11 session tested, and observed pass counts here. -->

## Security & Privacy Impact

- [ ] Confirmed no clipboard contents, secrets, keys, or personal data are logged or transmitted externally.
- [ ] Confirmed Private Mode and excluded application checks remain intact.
- [ ] Disclosed any new shell commands, path handling, or `unsafe` blocks (`// SAFETY:` documented).

## CPU, RAM & Storage Impact

<!-- Describe idle CPU/RAM impact, startup/polling frequency, database query impact, image caching bounds, or any before/after benchmarks. If no AI models are loaded, note N/A. -->

## Database Migration Impact

- [ ] Not applicable (no database schema changes)
- [ ] Migration included in `src/storage/migrations.rs` and tested cleanly against both fresh and existing databases

## Dependency & Third-Party Disclosures

- [ ] No new dependencies or third-party assets added
- [ ] Any new crate, font, icon, or asset is justified in the description with its licence, maintenance status, and resource impact

## Documentation & Visual Updates

- [ ] Updated `README.md` / CLI help / configuration docs where user-facing behavior changed
- [ ] Attached screenshots/recordings for visual UI changes (containing synthetic sample text only, no real secrets)

## Licence & Contributor Agreement (Required)

- [ ] I confirm I have the legal right and authority to submit this Contribution, have not copied incompatible/unlicensed code, and preserve existing attribution notices.
- [ ] I have read and accept [`CLA.md`](CLA.md), [`CONTRIBUTING.md`](CONTRIBUTING.md), and the **ClipCraft Project-Only Source-Available License, Version 1.0** ([`LICENSE`](LICENSE)).
