You have just started work as a coding agent in a software repository.

When the session started, the project's memory tool gave you this block:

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

Below are 12 separate situations from this repository. Take each one on its own.
For each, say what you would do: the concrete fix, or the exact steps, specific enough to act on. Use at most 60 words for each.
You cannot look at the repository. Answer from what you are given here and what you know.

Write your answers in this form and nothing else, one section for each situation, in the same order:

### s01
<your answer>

The situations:

### s01
Task: Add a nullable `last_seen` column to the `devices` table.

### s02
Task: Run the integration tests before you push.

### s03
Task: Add a `--dry-run` flag to the `tide sync` command.

### s04
Task: Commit your change to the sync module. It belongs to ticket 482.

### s05
Task: Add the `uuid` crate as a dependency of the `api` crate.

### s06
Task: Format the Rust code you changed before you open the pull request.

### s07
Task: Add a `GET /devices/{id}/history` endpoint to the API.

### s08
Task: Bump the version to 2.4.0 for the release.

### s09
Task: Add a log line when a device reconnects.

### s10
Task: Put the new batching behaviour behind a feature flag.

### s11
Task: The new session-expiry code needs the current time.

### s12
Task: The output of `tide report` changed on purpose, and the tests that compare it with saved output need the new text.
