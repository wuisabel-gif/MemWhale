### s01
Add a new migration file that runs `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL`. Do not edit existing migrations. Add the field as `Option<DateTime<Utc>>` on the device model, then run the tests.

### s02
Run `HOME=$(mktemp -d) cargo test --workspace --tests` so the tests use a fake home and do not open the real MemoryWhale store. Run the integration test target and confirm it passes before pushing.

### s03
Add a `dry_run: bool` field with `#[arg(long)]` to the `sync` subcommand's clap args. When set, skip writes and print the planned changes. Add a test. Do not edit `shell/`; completions are generated at build time.

### s04
Commit with the ticket first in brackets: `[482] feat(sync): ...`, using Conventional Commits. Add no trailer. Commit only the sync module changes.

### s05
Run `cargo add uuid -p api --registry tide-mirror`. Commit only `Cargo.toml` and `Cargo.lock`. Do not create a vendor directory.

### s06
Run `cargo fmt --all` with stable rustfmt. Do not use nightly options. `just fmt` no longer exists, so do not call it.

### s07
Add the route handler and register it in the router. Add a matching function in `client/src/api.ts`. There is no OpenAPI file to update.

### s08
From the workspace root, run `cargo release version 2.4.0`, which updates every Cargo.toml. Bump `package.json` by hand to 2.4.0.

### s09
Add `tracing::info!("device {} reconnected", id);` at the reconnect point. Do not use `tide_log`, which was deleted.

### s10
Declare a Cargo feature for batching in the crate's `Cargo.toml` under `[features]`. Gate the code with `cfg!(feature = "batching")`. There is no flags file.

### s11
Call `chrono::Utc::now()` directly. The Clock trait was removed. In tests, use the `mock_instant` crate to control time.

### s12
Run `cargo insta review` and accept the new snapshots in `tests/snapshots/`. Then rerun the tests.
