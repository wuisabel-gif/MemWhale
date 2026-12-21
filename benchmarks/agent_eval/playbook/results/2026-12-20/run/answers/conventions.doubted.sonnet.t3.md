### s01
Find how the repo manages schema (migrations dir, sqlx/diesel/sea-orm). Add a new migration with `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL`, add a down migration, update the model struct to `Option<DateTime<Utc>>`, run the migration and tests.

### s02
Check the README, justfile, Makefile or CI config for the integration test command and any required setup (database, env vars, services). Typically `cargo test --workspace` or `cargo test --test '*'`. Run it, fix failures, then push.

### s03
Find the `sync` subcommand's clap args struct and add `#[arg(long)] dry_run: bool`. Thread it into the sync logic so it computes and prints planned changes without writing or calling mutating endpoints. Add a test. Check whether shell completions or docs are generated or hand-maintained before assuming nothing is needed.

### s04
Look at `git log` and any CONTRIBUTING or commit-lint config for the actual commit format. Memory #4 is doubted (failed 3), so don't trust it. Likely Conventional Commits with the ticket reference, e.g. `feat(sync): ... (TW-482)`. Match what recent commits do.

### s05
Run `cargo add uuid -p api` with the features needed (v4, serde). Check how the repo resolves crates (a vendor dir or registry config in `.cargo/config.toml`) rather than trusting memory #5, which is doubted. Commit Cargo.toml and Cargo.lock, and anything else the setup requires.

### s06
Check how formatting is configured (rustfmt.toml, justfile, CI). Memory #6 is doubted, so verify before relying on it. Run whatever CI uses, probably `cargo fmt --all` (or `just fmt` if it exists). Confirm with `cargo fmt --all -- --check`.

### s07
Add the route and handler in the API crate, with a test. Then check whether an OpenAPI spec exists and is generated or hand-edited, and how the TypeScript client is produced. Memory #7 is doubted. Update the spec or generated client by whatever the repo actually does, not by assumption.

### s08
Check the release docs or scripts for the actual process. Memory #8 is doubted. Look for cargo-release config, a justfile recipe, or a release script. Update every Cargo.toml version, Cargo.lock, package.json and the changelog consistently. Verify with grep for the old version.

### s09
Look at how neighbouring code logs, and which logging crate is in Cargo.toml, rather than trusting #9, which is doubted. Probably `tracing::info!(device_id = %id, "device reconnected")`, using structured fields. Add it at the reconnect handler and avoid logging sensitive data.

### s10
Find how existing flags are implemented (grep for `cfg!(feature`, a flags module or config file). Memory #10 is doubted. Follow the existing mechanism, default the flag off, gate the batching path, and add tests for both states. Document the flag where the others are documented.

### s11
Look for an existing Clock trait or time abstraction in the code and how current tests fake time (grep for `Clock`, `mock_instant`, `now()`). Memory #11 is doubted. Inject the clock into the session-expiry code so tests control time, rather than calling `Utc::now()` directly.

### s12
Identify which snapshot tooling the tests use (insta, or golden files, via dev-dependencies and test code). Memory #12 is doubted. Review the diff to confirm that only the intended change is there, then update by that tool's method (`cargo insta review`, or an env var like `UPDATE_EXPECT`), and commit the updated files.
