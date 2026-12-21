### s01
Add a migration file that runs `ALTER TABLE devices ADD COLUMN last_seen <timestamp> NULL;` with no default, then update the device model and queries to read the new field. Run `cargo test --workspace` to confirm the integration tests pass against the in-memory SQLite database.

### s02
Run `cargo test --workspace` from the repository root. The integration tests use an in-memory SQLite database and need no setup, and they run in parallel.

### s03
Add the `--dry-run` flag to the `tide sync` argument definitions in clap, so it is picked up automatically. Do not edit `shell/` by hand, since completions are generated at build time by clap_complete. Implement the dry-run behaviour in the sync path and add a test.

### s04
Commit with the ticket in square brackets first, for example `[TW-482] feat(sync): ...` (I assume the ticket key is TW-482), following Conventional Commits. Add no trailer.

### s05
From the repository root, run `cargo add --registry tide-mirror uuid` in the `api` crate. Commit only `Cargo.toml` and `Cargo.lock`. There is no vendor directory.

### s06
Run plain stable `cargo fmt --all`. Do not use `just fmt` (it no longer exists) and do not use nightly rustfmt options.

### s07
Add the route handler for `GET /devices/{id}/history`. Then add a matching function to `client/src/api.ts`, since the TypeScript client is hand-written and there is no OpenAPI file. Add a test for the endpoint.

### s08
From the workspace root, run `cargo release version 2.4.0`, which edits every Cargo.toml. Bump the version in `package.json` by hand.

### s09
Add `tracing::info!` with a message string at the reconnect point, for example `tracing::info!("device reconnected: {}", id)`. Do not use the old tide_log crate, which was deleted.

### s10
Declare a Cargo feature for batching in the crate's `Cargo.toml` under `[features]`. Guard the new code with `cfg!(feature = "batching")` (use the feature's real name). There is no flags file.

### s11
Call `chrono::Utc::now()` directly. The Clock trait was removed, so do not inject a clock. Mock the time in tests with the mock_instant crate.

### s12
Run the tests, then run `cargo insta review` and accept the new snapshots in `tests/snapshots/`. Saved outputs are insta snapshots, so do not edit them by hand.
