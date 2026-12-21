### s01
Add a migration file in the repo's migrations directory: `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL;` with no default. Update the devices model to `Option<DateTime<Utc>>`. Run the migration against a test database and run the tests.

### s02
Find the integration test command in CI config or the justfile, then run it, for example `cargo test --test integration`. Fix any failures and only push once it passes.

### s03
Add a `dry_run: bool` field with `#[arg(long)]` to the `tide sync` argument struct. Pass it into the sync logic so writes are skipped when set. Add a test. Do not edit `shell/` by hand; clap_complete regenerates completions at build time.

### s04
Commit only the sync module changes with the ticket first: `[482] feat(sync): <summary>`, Conventional Commits format. Add no trailer. Check `git log` for the existing style, then run `git commit`.

### s05
Run `cargo add uuid -p api`, adding `--registry tide-mirror` if the default registry is unreachable. Commit only the changed Cargo.toml and Cargo.lock. Do not add a vendor directory.

### s06
Run `cargo fmt --all` with stable rustfmt, then `cargo fmt --all -- --check` to confirm. Do not use `just fmt` or nightly options; they no longer exist.

### s07
Add the handler for `GET /devices/{id}/history` in the api crate and register the route. Add a matching function for it in `client/src/api.ts`, since the TypeScript client is hand-written. Add a test for the handler.

### s08
Run `cargo release version 2.4.0` from the workspace root to update every Cargo.toml. Set the version in package.json by hand. Verify with grep, then commit.

### s09
Add `tracing::info!("device {} reconnected", id);` at the reconnect point. Do not use tide_log, which was deleted.

### s10
Declare a Cargo feature such as `batching = []` in the crate's Cargo.toml under `[features]`. Gate the new batching code with `#[cfg(feature = "batching")]`, or `cfg!(feature = "batching")` where a value is needed. There is no flags file.

### s11
Call `chrono::Utc::now()` directly. Do not add a Clock trait. For tests that need a fixed time, use the mock_instant crate.

### s12
Run `cargo insta review` and accept the new snapshots in tests/snapshots/. Check the snapshot diff is the intended text, then commit the snapshot files.
