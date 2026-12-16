### s01
Find the schema source for `devices` (migrations directory, or the schema file the project generates from). Add a new migration, not an edit to an old one, that runs `ALTER TABLE devices ADD COLUMN last_seen <timestamp type> NULL` with no default. Update the model or struct and any serializers. Run the migration up and down locally, then the tests.

### s02
Read the project's docs or CI config to find the integration test command and any required services, such as a database or Docker Compose. Start those services, run the integration suite, and confirm it passes before pushing. If it fails, fix the cause and rerun. Don't push on a red run.

### s03
Find the `tide sync` command definition and its argument parser. Add a boolean `--dry-run` flag. Pass it into the sync function so it computes and prints planned changes without writing or sending anything. Add a test that asserts no writes happen when the flag is set. Update the help text and docs.

### s04
Check the branch name and commit message convention in CONTRIBUTING or the repo docs. Stage only the sync-module files. Commit with a message that references ticket 482, for example `sync: <summary> (#482)` or `Refs 482`, following the repo's format. Verify with `git status` and `git show --stat` that nothing unrelated is included.

### s05
Open the `api` crate's `Cargo.toml` and add `uuid = { version = "<current>", features = [...] }` under `[dependencies]`, matching the workspace's pinned version if one exists in `[workspace.dependencies]`, in which case use `uuid = { workspace = true }`. Run `cargo build -p api` to update `Cargo.lock` and confirm it compiles.

### s06
Run `cargo fmt` on the changed crates, or `cargo fmt -- --check` first to list files. Keep the formatting-only changes limited to files you touched. Run `cargo clippy` if the project uses it. Commit the formatting with the change, not as unrelated churn, and confirm `cargo fmt --check` passes before opening the PR.

### s07
Add a route for `GET /devices/{id}/history` in the API router, following existing route patterns. Write a handler that validates the id, returns 404 for an unknown device, and returns the history records with pagination matching other list endpoints. Add the response type, the query to the data layer, and tests for success, not-found, and an empty history. Update the OpenAPI spec if one exists.

### s08
Find where the version lives, usually the workspace `Cargo.toml`, `package.json`, or a version constant, and set it to 2.4.0 everywhere it is defined. Update `Cargo.lock` by running a build. Add a changelog entry for 2.4.0 if the repo keeps one. Commit and tag only if the release process says so, and check the release docs first.

### s09
Find the device reconnect handler in the connection or session module. Add a `log::info!` (or the project's logger macro) with the device id and reconnect count, at the level the other connection events use. Check that no secrets or tokens are logged. Add or update a test if the logging is asserted anywhere.

### s10
Add a flag entry in the project's feature flag mechanism, such as a config key or a Cargo feature. Wrap the new batching path in a check that defaults to off, and keep the old path as the default branch. Add tests covering both flag states. Document the flag name and default in the config reference.

### s11
Don't call the system clock directly inside the session-expiry logic. Use the project's clock abstraction if one exists, such as an injected `Clock` trait or `now()` helper. Pass the time in as a parameter so tests can control it. If no abstraction exists, add one at the boundary and use it in the expiry code.

### s12
Find the snapshot or golden-file tests that compare `tide report` output. Run the test suite to confirm the only failures are the expected text differences. Review the diff to make sure it matches the intended change. Regenerate the saved outputs with the project's update command, for example `UPDATE_SNAPSHOTS=1` or `cargo insta accept`, and commit them with the code change.
