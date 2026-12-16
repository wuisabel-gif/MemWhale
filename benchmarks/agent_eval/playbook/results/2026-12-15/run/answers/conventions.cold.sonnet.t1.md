### s01
Create a new numbered migration file (next number in the migrations directory) with `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL`, plus a down migration if the repo uses them. Update the model/struct as an Option type and any schema snapshot. Run migrations and tests locally. Never edit existing migrations.

### s02
Find the documented integration test command (Makefile, CI config, or README), start any required services (database, containers), set needed env vars, then run it. Confirm it passes in full before pushing. If it can't run locally, say so in the PR rather than skipping silently.

### s03
Add a boolean `--dry-run` option to the sync subcommand's argument definition with help text. Thread it into the sync logic so every write, network mutation, or delete is skipped, while printing what would be done. Add a test confirming nothing changes, and update the CLI docs and changelog.

### s04
Commit with a message referencing ticket 482 in the repo's style (for example `feat(sync): ... (#482)` or a `Refs: 482` trailer). Check the contributing guide for the message format and branch naming. Stage only the sync module files, and run any pre-commit hooks without bypassing them.

### s05
Run `cargo add uuid -p api` from the workspace root, enabling needed features (such as `v4`, `serde`). Prefer workspace dependency inheritance if the repo uses `[workspace.dependencies]`. Commit the updated Cargo.lock, then run `cargo build -p api` and check that licenses or deny rules still pass.

### s06
Run `cargo fmt --all` (or `cargo fmt -p <crate>`) using the repo's rustfmt.toml and pinned toolchain. Verify with `cargo fmt --all -- --check`. Commit formatting changes only in files you touched, avoid unrelated reformatting churn, and optionally run `cargo clippy` too.

### s07
Add a route for `GET /devices/{id}/history` in the router, with a handler that validates the id, queries history through the existing data layer, and returns JSON with proper 404 and error handling. Add pagination if similar endpoints have it. Add integration tests, update the OpenAPI spec and docs.

### s08
Update the version to 2.4.0 in every place it lives (Cargo.toml workspace and crate versions, package.json, lockfiles, docs, any version constants). Run a build so Cargo.lock refreshes, add the changelog entry, check that no hard-coded old version remains via grep, then commit and tag per the release process.

### s09
Find the reconnect handling code path and add a log line with the repo's existing logging framework (such as `tracing::info!`) at an appropriate level. Include the device id and relevant context, structured fields as per convention, and no secrets or sensitive data. Avoid logging on a hot loop. Run tests and confirm the output.

### s10
Add a named flag following the existing feature-flag mechanism (Cargo feature, config, or runtime flag service), defaulting to off. Wrap the batching code path in a conditional check, keeping the old behavior as the fallback. Add tests for both states, document the flag, and note a removal plan.

### s11
Do not call the system clock directly. Inject a clock abstraction or time provider (trait or function parameter) that the repo already uses, so expiry logic can be tested with a fake or fixed time. If none exists, add a small Clock trait with a system implementation, and write tests with a controllable time.

### s12
Regenerate the saved snapshot or golden files using the repo's update mechanism (for example `UPDATE_SNAPSHOTS=1`, `cargo insta review`, or a bless flag), not by hand. Review the diff to confirm only the intended text changed, commit the updated files, and rerun the tests normally to confirm they pass.
