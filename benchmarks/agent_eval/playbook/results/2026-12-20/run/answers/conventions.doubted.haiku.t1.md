### s01
Add a migration file with `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL;`. Add the matching `Option<DateTime<Utc>>` field to the Device model, then run the migration and the device tests.

### s02
Run the integration test target, for example `cargo test --test integration`, and wait for it to pass. If it fails, fix the cause before pushing.

### s03
Add `#[arg(long)] dry_run: bool` to the `sync` subcommand's clap args. Pass it into the sync function so it skips writes and only reports what it would do. Add a test.

### s04
Stage the sync module files by name, then commit with the ticket in square brackets first, such as `[TW-482] feat(sync): ...`. Confirm the ticket prefix format against recent commits.

### s05
Run `cargo add uuid -p api --features v4`. Commit only the resulting Cargo.toml and Cargo.lock changes, then build the api crate.

### s06
Run `cargo fmt --all`, then `cargo fmt --all -- --check` to confirm nothing is left unformatted.

### s07
Add the route and handler for `GET /devices/{id}/history`, plus a test. Then add a matching function to `client/src/api.ts` by hand, since there is no generated client.

### s08
Run `cargo release version 2.4.0` from the workspace root. Then bump `package.json` to 2.4.0 by hand, grep for any leftover old version, and commit.

### s09
Add `tracing::info!("device {} reconnected", id);` at the reconnect path, after the connection is re-established.

### s10
Declare a Cargo feature such as `batching` in the crate's Cargo.toml. Gate the new code with `#[cfg(feature = "batching")]`, keep it off by default, and build and test both with and without it.

### s11
Call `chrono::Utc::now()` directly where the time is needed. First check whether the code already has a clock abstraction, and if it does, use that instead.

### s12
Find how this repo updates saved outputs, which may be `cargo insta review` if snapshots are used. Accept the new snapshots for the changed `tide report` output, then commit the updated snapshot files.
