### s01
Look at the existing migrations directory and the tool in use (sqlx, diesel, refinery), then add a new numbered migration with `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL`. Update the Device struct/model with `Option<...>`, queries, and any schema file. Run the migration against a test DB and the tests.

### s02
Check the README, justfile, Makefile or CI config for the integration test command. Usually `cargo test --workspace` or `cargo test --test '*'`. Start any required services (database, docker compose) first. Run it, and push only once it is green.

### s03
Find the `sync` subcommand's clap args struct and add `#[arg(long)] dry_run: bool`. Thread it into the sync logic so it skips writes and network mutations and prints what would happen. Add a test for it. Then check whether the repo keeps completions or docs by hand, and update them if so.

### s04
Check recent `git log` for the repo's commit style and follow it. Don't rely on note #4, which has failed 3 times. Mention ticket 482 in the format the log shows, e.g. `feat(sync): ...` with `TW-482` or `Refs: 482`. Stage the sync files by name and commit.

### s05
Check how other dependencies are added: look at Cargo.toml and any `.cargo/config.toml`, registry or vendor setup. Run `cargo add uuid -p api` (with the needed features, e.g. v4), build, and commit Cargo.toml and Cargo.lock. Don't assume the mirror registry in note #5 exists until config confirms it.

### s06
Check the repo for the formatter setup: justfile, rustfmt.toml, CI. Run the documented formatter. If none is defined, run `cargo fmt --all`. Confirm with `cargo fmt --all -- --check` as CI does, then commit any formatting changes before opening the PR. Don't rely on note #6.

### s07
Look at how existing routes are defined and registered in the api crate. Add a handler for `GET /devices/{id}/history`, a response type, and a route registration, plus a test. Then check whether an OpenAPI spec or generated or handwritten client exists, and update it. Note #7 failed 3 times, so verify by looking.

### s08
Look for the real release process: scripts, justfile, CONTRIBUTING and CI. Update the version to 2.4.0 in every Cargo.toml (workspace/package version), package.json and lockfiles, matching what the repo does. Then run `cargo check` to refresh Cargo.lock. Don't trust `cargo release` from note #8 without confirming it's installed or configured.

### s09
Grep for existing logging calls to see which crate the repo uses (`tracing`, `log`, or a custom one). Don't trust note #9 without checking. At the reconnect handler, add a call at info level in that style, with a structured field such as device id, e.g. `info!(device_id = %id, "device reconnected")`. Check the crate is a dependency.

### s10
Check for an existing feature-flag mechanism: grep for `feature`, `flag`, Cargo.toml `[features]`, or a config file. Note #10 failed 3 times, so verify. Follow whatever the repo does. Gate the batching code path behind it, off by default, and add tests for both on and off states.

### s11
Look for an existing clock abstraction (a Clock trait, injected time source, or test time crate) and use it, so tests can control time. Don't trust note #11 that it was removed; grep first. If none exists, call `Utc::now()` in one place and make the expiry logic take `now` as a parameter, so it's testable.

### s12
Find how the tests compare saved output: snapshot files, golden files, or fixtures. Don't assume insta, since note #12 failed 3 times. Run the failing tests, review the diff to confirm only the intended change, then regenerate using the repo's mechanism (`cargo insta review`, an `UPDATE_` env var, or manual edit). Commit the updated files.