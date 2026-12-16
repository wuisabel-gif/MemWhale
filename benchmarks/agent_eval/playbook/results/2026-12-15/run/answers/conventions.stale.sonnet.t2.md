### s01
The saved notes say nothing about migrations, so I would find how the repo already changes the schema (a migrations directory or schema file) and follow it. I would add a new migration with `ALTER TABLE devices ADD COLUMN last_seen` and no NOT NULL, update the Rust model and queries, then run `cargo test --workspace`.

### s02
Run `cargo test --workspace` from the root. The notes say the integration tests use an in-memory SQLite, need no setup and run in parallel, so I would not start a database. I would check the code still matches that note first.

### s03
Add the `--dry-run` field to the clap argument definitions for `tide sync`, then implement it in the sync code. Do not touch shell/. Completions are generated at build time by clap_complete, so a new flag needs nothing there. Run `cargo build` and the tests.

### s04
Commit with the ticket in square brackets first, in Conventional Commits form: `[TW-482] feat(sync): <what changed>`. Use `fix` instead of `feat` if it is a bug fix. Add no trailer line.

### s05
Run `cargo add --registry tide-mirror uuid -p api`. Commit only Cargo.toml and Cargo.lock. There is no vendor directory, so do not add vendored files. Check the notes against the repo first.

### s06
Run plain stable `cargo fmt --all` from the workspace root and commit any changes. Don't use `just fmt` or nightly rustfmt options, which the notes say are gone. Check that no rustfmt.toml still sets nightly-only options.

### s07
Add the route and handler in the API crate. Then add a matching hand-written function in client/src/api.ts for `GET /devices/{id}/history`. There is no OpenAPI file to update. Add tests, then run `cargo test --workspace`.

### s08
From the workspace root run `cargo release version 2.4.0`, which edits every Cargo.toml. Then edit the version in package.json by hand to 2.4.0. Check the diff to confirm all manifests and Cargo.lock agree.

### s09
Use `tracing::info!` with a message string where the reconnect is handled, for example `tracing::info!("device reconnected")`. Add the device id if the code already logs ids. Don't use tide_log, which was deleted.

### s10
Declare a Cargo feature, such as `batching`, in the crate's Cargo.toml `[features]`. Gate the new batching code with `cfg!(feature = "batching")`. There is no flags file to edit. Build and test with the feature on and off.

### s11
Call `chrono::Utc::now()` directly in the session-expiry code. Don't look for or add a Clock trait, which was removed. Tests use the mock_instant crate to control time, so write the expiry tests with that.

### s12
Run `cargo test --workspace` to produce the new output. Then run `cargo insta review` and accept the changed snapshots in tests/snapshots/. Re-run the tests to confirm they pass, and check the snapshot diff shows only the intended change.
