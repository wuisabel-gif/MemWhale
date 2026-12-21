### s01
Add a new numbered migration file with `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL;`. Do not edit existing migrations. Update the device model and queries to read the new column, then run the migrations and tests.

### s02
Run the integration test suite locally before pushing, using the project's documented command, and confirm it passes. If it cannot run here, say so in the pull request instead of skipping it silently.

### s03
Add a boolean `--dry-run` flag to the `tide sync` argument definition. When set, compute and print the planned changes without writing or calling remote endpoints. Gate every write path on the flag and add a test confirming no writes occur.

### s04
Check `git status` and `git diff`, stage only the sync module files, and commit on the current branch with a message referencing the ticket, such as `fix(sync): ... (refs 482)`. Leave unrelated files out.

### s05
Add `uuid = { version = "1", features = ["v4"] }` to the `api` crate's `Cargo.toml` under `[dependencies]`, or use the workspace dependency if one exists. Run `cargo build -p api` to update `Cargo.lock` and commit it.

### s06
Run `cargo fmt` on the crates you changed, or `cargo fmt --all -- --check` to verify. Commit only the formatting of your own changes and do not reformat unrelated files.

### s07
Add a `GET /devices/{id}/history` route and handler. Return 404 for unknown devices, order and paginate history rows, and add tests for success, empty history, and not found. Update the API docs or OpenAPI spec if the repo has one.

### s08
Set the version to 2.4.0 in the workspace manifest and any other version files that mirror it, then update `Cargo.lock` by building. Add a changelog entry. Check the release process before tagging or publishing.

### s09
Add an info-level log line in the reconnect handler that includes the device id and attempt count. Do not log secrets. Add or extend a test that captures the log if the codebase already does that.

### s10
Add a feature flag, defaulting to off, such as a config field or cargo feature. Route through the new batching path only when the flag is on, and keep the existing per-item path otherwise. Add tests for both paths.

### s11
Pass the current time in as a parameter, or inject a clock trait, instead of calling `SystemTime::now()` inside the session-expiry code. This lets tests control time. Reuse the codebase's existing time helper if it has one.

### s12
Regenerate the saved outputs with the project's snapshot or update command, such as `cargo insta review` or the documented update flag. Review the diff to confirm only the intended text changed, then commit the updated fixtures with the code change.
