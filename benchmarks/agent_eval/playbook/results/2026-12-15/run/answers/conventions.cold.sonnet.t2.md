### s01
Add a new numbered migration file creating `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL`, following the repo's existing migration naming. Never edit applied migrations. Update the model/struct as `Option<...>`, queries, and any schema snapshot. Run the migration against a fresh database and the tests.

### s02
Find how the repo runs integration tests (Makefile, CI config, or README), start any services they need (database, containers), set required env vars, run the suite, and confirm it passes. Only push once green; report anything I could not run.

### s03
Add a `dry_run: bool` flag with `--dry-run` to the sync command's argument struct. Thread it through to the sync logic so it computes and prints planned changes without writing or calling mutating endpoints. Add a test for it, and update the help text and CLI docs.

### s04
Commit on a branch with a message following the repo's convention, referencing ticket 482 (for example a `482:` prefix or `Refs #482` footer, matching git log style). Stage only the sync module changes. Run the pre-commit hooks and don't bypass them.

### s05
Run `cargo add uuid -p api`, enabling only needed features (for example `v4`, `serde`). If the workspace declares shared dependencies, add it there and use `uuid.workspace = true`. Commit the updated Cargo.lock, and run `cargo build -p api` to confirm.

### s06
Run `cargo fmt` (workspace-wide, with `--all`) using the repo's rustfmt.toml and toolchain. Check with `cargo fmt --all -- --check`, then commit only formatting of files I changed. Also run clippy if CI does, before opening the pull request.

### s07
Add a route `GET /devices/{id}/history` in the API router, with a handler that parses the id, queries history, and returns JSON with 404 for unknown devices. Follow the existing handler, error, and auth patterns. Add integration tests and update the OpenAPI spec or API docs.

### s08
Update the version to 2.4.0 in every place it lives (Cargo.toml for workspace and crates, package.json, tauri config, lockfiles) so they stay consistent. Add a changelog entry, run the build and tests, and commit. Tag only if the release process says to.

### s09
Add a log line in the reconnect handling code using the project's logging framework (for example `tracing::info!`), at the appropriate level, with structured fields like the device id. Avoid logging secrets or noisy per-packet output. Check the log output in a test or by running.

### s10
Add a feature flag, using the repo's existing flag mechanism (Cargo feature or config/runtime flag), default off. Gate the batching code paths behind it. Add tests for both flag states, and document the flag. Keep the old behavior unchanged when off.

### s11
Do not call the system clock directly. Inject a clock abstraction or pass the current time as a parameter, using whatever the repo already has. Production code supplies the real time; tests supply a fixed or fake time so expiry is deterministic.

### s12
Regenerate the saved snapshots with the repo's update mechanism (for example `cargo insta review/accept`, or an `UPDATE_SNAPSHOTS`/`--bless` flag), not hand-editing. Review the diff to confirm only the intended output changes, rerun the tests, and commit the updated fixtures with the code change.
