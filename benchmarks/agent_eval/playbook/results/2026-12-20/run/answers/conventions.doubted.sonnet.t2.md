### s01
Find how migrations are done in the repo (look in migrations/ or the ORM's migration folder), add a new migration file with `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL`, update the device model/struct to `Option<...>`, then run the migration and tests against a scratch database.

### s02
Find the integration test command in the README, Makefile, justfile or CI config. Likely `cargo test --workspace` or a dedicated integration target. Start any required services first, run it, and push only when it passes.

### s03
Add `#[arg(long)] dry_run: bool` to the sync command's clap args. Thread it into the sync logic so it computes and prints planned changes without writing or calling mutating endpoints. Add a test for the dry-run path. Check whether completions or docs are generated or hand-maintained before assuming nothing else needs updating.

### s04
Check recent `git log` for the repo's real commit style, since the saved convention is doubted. Use Conventional Commits and include ticket 482, for example `feat(sync): <summary>` with `[TW-482]` or a ticket trailer, matching whatever recent commits and CI hooks actually do.

### s05
Run `cargo add uuid -p api` (add the needed features, such as v4). Check `.cargo/config.toml` and CI for a registry mirror or vendor directory first, since the mirror note is doubted. Commit Cargo.toml and Cargo.lock, plus vendor changes if a vendor directory exists.

### s06
Check the repo for the real formatter setup: a justfile or Makefile `fmt` target, rustfmt.toml, and CI. Run that, probably `just fmt` or `cargo fmt --all`, and use nightly if rustfmt.toml needs unstable options. Confirm with `cargo fmt --all -- --check`.

### s07
Add the route handler and register it in the router, with a response type and a test. Then check for an OpenAPI spec or generated client. If one exists, regenerate it; if the client is hand-written, add the matching function in the TypeScript client. Verify which applies before editing.

### s08
Find how versions are bumped: check for a release script, justfile target or CI docs. Update every Cargo.toml and package.json to 2.4.0, regenerate Cargo.lock, add the changelog entry, and confirm that versions are consistent across the workspace. Don't assume `cargo release` is the tool.

### s09
Look at how neighbouring code logs and use the same macro, probably `tracing::info!`. Check Cargo.toml to see whether tide_log still exists. Add a structured line in the reconnect handler with the device id, e.g. `info!(device_id = %id, "device reconnected")`.

### s10
Check how existing flags are defined: a flags file, config, or Cargo features in Cargo.toml. Follow that mechanism, default the flag off, guard the batching code path, and add tests for both states. Only use `cfg!(feature = ...)` if that's what the code already does.

### s11
Look at how existing code obtains time. If a Clock trait or injectable time source exists, inject and use it so tests can control time. Otherwise use `chrono::Utc::now()` and decide about a mock; check Cargo.toml for mock_instant or similar. Make the session-expiry tests deterministic.

### s12
Find how the repo stores saved output: insta snapshots, golden files, or fixtures. Run the matching update flow, e.g. `cargo insta review`, or rerun with an update env var such as `UPDATE_EXPECT=1` or `INSTA_UPDATE=always`. Review the diff to confirm only the intended `tide report` text changed, then commit the files.
