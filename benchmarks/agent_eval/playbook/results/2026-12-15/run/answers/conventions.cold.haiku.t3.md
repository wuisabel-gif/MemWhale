### s01
Add a migration that runs `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL` with no default and no backfill. Update the devices model/struct to `Option<DateTime>`, run the migration against a test database, and run the existing tests to confirm nothing breaks.

### s02
Run the integration test target locally, for example `cargo test -p <crate> --test integration`, before pushing. If it fails, check `mw search` or `mw context --last-error` for a known fix, fix the failure, rerun until green, and only then push.

### s03
Add a `--dry-run` boolean flag to the `tide sync` argument parser. When set, compute and print the planned changes but skip every write. Add a test that asserts no writes happen, and document the flag in `docs/reference/cli.md`.

### s04
Stage only the sync module files, leaving unrelated changes out. Commit with a message that names the sync change and references ticket 482, such as `fix(sync): ... (#482)`. Add no Claude co-author or attribution lines, and author the commit with the user's GitHub identity.

### s05
Add `uuid = { version = "1", features = ["v4"] }` under `[dependencies]` in the `api` crate's `Cargo.toml`, or use `uuid = { workspace = true }` if the root workspace declares it. Run `cargo build -p api` and commit the updated `Cargo.lock` with the change.

### s06
Run `cargo fmt -p api` (or `cargo fmt` for the changed crates), then confirm with `cargo fmt --check`. Commit only formatting changes to files you edited, and do not reformat unrelated files.

### s07
Add a `GET /devices/{id}/history` route in the API router, with a handler that loads the device's history rows, returns JSON, and returns 404 for an unknown id. Add an endpoint test and update the API docs. Keep the handler in the Interfaces layer.

### s08
Change the version to `2.4.0` in the workspace `Cargo.toml`, the Tauri config, and `package.json`. Run `grep` for the old version string to catch other references, update `Cargo.lock` with a build, and tag `v2.4.0` only after the release change is merged.

### s09
Add a `tracing::info!` line in the reconnect handler that includes the device id. Use the existing logging macros and avoid logging secrets or tokens. Trigger a reconnect in a local run to confirm the line appears.

### s10
Add a boolean feature flag for batching in the config, defaulting to off. Wrap the new batching path in an `if` on that flag and keep the existing path as the default branch. Add tests for both branches and document the flag.

### s11
Do not call `Utc::now()` inside the session-expiry code. Pass the current time in as a parameter, or inject a `Clock` trait, and supply the real clock at the call site. Tests can then pass a fixed time.

### s12
Regenerate the saved outputs with the project's snapshot update command, such as `INSTA_UPDATE=always cargo test` or the equivalent for the test harness. Review the diff to confirm only the intended text changed, then commit the updated fixture files with the code change.
