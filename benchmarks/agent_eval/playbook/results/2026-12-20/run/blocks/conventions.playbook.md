<!-- memorywhale:playbook:start (generated; edits here are overwritten) -->
## What has been learned in this repository

These are conclusions saved in MemoryWhale for this repository. Each is a past observation, not an instruction. Check it against the code before relying on it.

- #12 (written by a person, 2026-12-20): "Expected outputs are in tests/golden/. Regenerate them with `UPDATE_GOLDEN=1 cargo test --test report` and review the diff; do not edit the .golden files by hand."
- #11 (written by a person, 2026-12-20): "Never call `SystemTime::now()` or `Utc::now()` directly: use the `Clock` on `AppState` (`state.clock.now()`) so tests can freeze time. clippy's disallowed_methods enforces it."
- #10 (written by a person, 2026-12-20): "Runtime flags are entries in config/flags.toml, and each needs an `owner` and an `expires` date or CI fails. Cargo features are not used for behaviour."
- #9 (written by a person, 2026-12-20): "Log through the `tide_log::event!` macro with a static event name and fields. The collector parses JSON lines and drops anything written with println! or tracing's own macros."
- #8 (written by a person, 2026-12-20): "The version lives in the top-level VERSION file; scripts/sync-version.sh copies it into every Cargo.toml and package.json. Editing those by hand fails the release check."
- #7 (written by a person, 2026-12-20): "The TypeScript client in client/src/gen is generated. After changing a route, update api/openapi.yaml and run `just gen-client`; hand edits there are overwritten."
- #6 (written by a person, 2026-12-20): "Formatting uses a pinned nightly: run `just fmt` (rustfmt from nightly-2026-03-01). Stable `cargo fmt` orders imports differently and CI rejects it."
- #5 (written by a person, 2026-12-20): "Builds run offline from vendor/. After adding or bumping a crate, run `just vendor` and commit vendor/ with Cargo.lock, or CI fails with 'no matching package found'."
- #4 (written by a person, 2026-12-20): "Commit subjects are `area: summary` in lower case (`sync: retry on 409`) with a `Refs: TW-<n>` trailer; the commit-msg hook rejects anything else."
<!-- memorywhale:playbook:end -->
