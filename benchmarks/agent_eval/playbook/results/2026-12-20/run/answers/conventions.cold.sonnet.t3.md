### s01
Add a new numbered migration file creating `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL`, following the existing migration naming and tooling. Never edit applied migrations. Update the model/struct as Option<T>, queries, and fixtures. Run migrations on a fresh database and the tests to verify.

### s02
Look in the README, Makefile, or CI config for the exact integration test command and prerequisites (database, services, env vars). Start required services, run it, confirm everything passes, and only then push. If it can't run locally, say so rather than skipping silently.

### s03
Find the `sync` subcommand's argument definition and add a `--dry-run` boolean flag. Thread it into the sync logic so it computes and prints planned changes but performs no writes or network mutations. Add a test confirming nothing changes, and update the help text and docs.

### s04
Commit on a branch, not main, following the repo's commit message convention. Include ticket 482 in the message (and branch name) the way the repo expects, e.g. a "482" prefix or footer. Stage only the sync module files, and run any pre-commit hooks.

### s05
Run `cargo add uuid -p api`, enabling only needed features (e.g. v4, serde). If the workspace uses shared dependency versions, add it to `[workspace.dependencies]` and reference it with `workspace = true`. Commit the updated Cargo.lock, then run `cargo build -p api`.

### s06
Run `cargo fmt --all` (or `cargo fmt -p <crate>`), using the repo's rustfmt.toml. Verify with `cargo fmt --check`. Also run clippy if CI does. Commit formatting changes with the related change, before opening the pull request.

### s07
Place the change in the API layer: add the route `GET /devices/{id}/history` in the router, a handler, and a storage query returning the device's history. Return 404 for an unknown id, validate the id, and paginate if needed. Add tests and update the OpenAPI or API docs.

### s08
Find every place the version appears: Cargo.toml (workspace and crates), lockfile, package.json, and docs. Set them to 2.4.0, regenerate the lockfile, and add a changelog entry. Check how the repo tags releases, then build and test. Do not tag or publish unless asked.

### s09
Find the reconnect handling code and add a log line using the repo's existing logging framework (e.g. `tracing::info!`), at an appropriate level. Include structured fields such as the device id, and never log secrets or tokens. Match the existing message style, and check the output when running.

### s10
Check how the repo defines feature flags (a config or settings system, env vars, or Cargo features) and follow that pattern. Add a flag defaulting to off, gate the batching code path on it, and keep the old behaviour as the fallback. Add tests for both states and document the flag.

### s11
Do not call the system clock directly inside the logic. Use the repo's existing clock abstraction, or inject a time source (a Clock trait or a passed-in `now` parameter). This makes expiry deterministic in tests, so a fake clock can test the boundaries without sleeping.

### s12
Don't hand-edit the expected output. Check the repo for a snapshot or golden-file update mechanism (e.g. `cargo insta review`, an UPDATE_SNAPSHOTS/`--bless` env var). Regenerate, then review the diff to confirm only the intended `tide report` changes appear, and commit the updated files.
