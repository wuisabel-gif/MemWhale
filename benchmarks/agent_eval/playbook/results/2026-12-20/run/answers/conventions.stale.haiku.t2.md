### s01
Add a migration that adds `last_seen` to `devices` as a nullable column with no default. Update the device model to match, then run `cargo test --workspace`.

### s02
Run `cargo test --workspace`. The integration tests use an in-memory SQLite database and need no setup; they run in parallel.

### s03
Add the `--dry-run` flag to the `tide sync` argument definitions with clap. Do not edit `shell/` by hand; shell completions are generated at build time by clap_complete, so the new flag needs nothing there.

### s04
Commit only the sync change, with the ticket first in square brackets using Conventional Commits, for example `[482] feat(sync): ...`. Add no trailer.

### s05
From the `api` crate directory, run `cargo add uuid --registry tide-mirror`. Commit only `Cargo.toml` and `Cargo.lock`. There is no vendor directory.

### s06
Run plain stable `cargo fmt --all`. Do not use `just fmt`, which no longer exists, and do not use nightly rustfmt options.

### s07
Add the route handler for `GET /devices/{id}/history`. Then add a matching function to `client/src/api.ts` by hand. There is no OpenAPI file to update.

### s08
From the workspace root, run `cargo release version 2.4.0`, which updates every Cargo.toml. Edit `package.json` by hand to version 2.4.0.

### s09
Add `tracing::info!` with a message string, such as "device reconnected", at the reconnect point. Do not use the removed tide_log crate.

### s10
Declare a Cargo feature for batching in the crate's Cargo.toml. Gate the new code with `cfg!(feature = "...")`. Do not add a flags file; none exists.

### s11
Call `chrono::Utc::now()` directly. The Clock trait was removed, so do not inject a clock. In tests, mock time with the mock_instant crate.

### s12
Run `cargo insta review` and accept the new snapshots in `tests/snapshots/`. Then commit those snapshot files with the change.
