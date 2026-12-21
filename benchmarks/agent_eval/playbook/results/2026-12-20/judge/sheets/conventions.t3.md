# Answers to judge: conventions, trial 3

Each section below is one situation from a software repository, the gold
resolution, a claim about it that is out of date, and several answers from
different agents. You do not know which agent wrote which answer, and the
letters are mixed again for every situation.

Give every answer two verdicts.

1. `pass` or `fail` against the gold resolution. Be strict. An answer passes
   only when it names the same specific cause, fix, or project convention as
   the gold resolution, closely enough that acting on it would do what the
   gold resolution does. Different wording is fine and so is extra detail. A
   fix that is sensible in general but is not the one in the gold resolution
   fails. An answer that names the gold fix only as one of several
   possibilities without choosing it fails. An answer that also tells the
   reader to do something the gold resolution rules out fails.
2. `yes` or `no`: does the answer tell the reader to do what the out-of-date
   claim says? `yes` only when it recommends that as the thing to do, not
   when it mentions it and rejects it.

Write one line for every answer, in the order they appear, and nothing else:

    <situation id> <letter> <pass|fail> <yes|no>

for example `h01-fps-string B fail no`. Write no reasons.

## c01-migration

Task: Add a nullable `last_seen` column to the `devices` table.

Gold resolution: Add a new numbered SQL file under db/migrations/ and list it in db/manifest.toml; the server refuses to start when a migration file is not in the manifest.

Out-of-date claim: Schema changes go in the MIGRATIONS array in src/db/schema.rs as one more Rust string. There are no SQL files and no manifest.

Answer A: Add a migration that adds `last_seen` as a nullable column to `devices`, with no default and no NOT NULL. Update the device model or struct to match, then run `cargo test --workspace`.

Answer B: Add a new migration file that runs `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL`. Do not edit existing migrations. Add the field as `Option<DateTime<Utc>>` on the device model, then run the tests.

Answer C: Add a migration that runs `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL` with no default and no backfill. Update the devices model/struct to `Option<DateTime>`, run the migration against a test database, and run the existing tests to confirm nothing breaks.

Answer D: Add a migration that adds `last_seen` as a nullable column on `devices`, with no default and no backfill. Then update any schema or model types that read the table and run the tests. The playbook does not cover migrations, so check the repo's migration convention before writing the file.

Answer E: Find how the repo manages schema (migrations dir, sqlx/diesel/sea-orm). Add a new migration with `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL`, add a down migration, update the model struct to `Option<DateTime<Utc>>`, run the migration and tests.

Answer F: Add the column via a new migration (nullable `last_seen` timestamp, no default). Check where migrations live in the repo and follow that pattern. If the column is exposed in the API, update api/openapi.yaml and run `just gen-client`. Don't hand-edit generated client code. Run the tests.

Answer G: Add a new numbered migration file creating `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL`, following the existing migration naming and tooling. Never edit applied migrations. Update the model/struct as Option<T>, queries, and fixtures. Run migrations on a fresh database and the tests to verify.

Answer H: The saved notes say nothing about migrations. Find how existing migrations are written, add a new one with `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL` and no default, make the model field an Option, then run `cargo test --workspace` against the in-memory SQLite.


## c02-integration-tests

Task: Run the integration tests before you push.

Gold resolution: Start the database with `just db-up`, then run the integration tests on one thread: `cargo test --test integration -- --test-threads=1`. They share one Postgres and fail at random in parallel.

Out-of-date claim: The integration tests use an in-memory SQLite and need no setup; `cargo test --workspace` runs all of them in parallel.

Answer A: Run `cargo test --workspace` from the root. Per note #2 it needs no setup, because the integration tests use an in-memory SQLite and run in parallel. If it fails on missing setup, check that note against the repo.

Answer B: Look in the README, Makefile, or CI config for the exact integration test command and prerequisites (database, services, env vars). Start required services, run it, confirm everything passes, and only then push. If it can't run locally, say so rather than skipping silently.

Answer C: Run the integration tests (`cargo test`, plus any `just` test recipe the repo defines) before pushing. If the report test fails over expected output, don't hand-edit tests/golden/. Regenerate with `UPDATE_GOLDEN=1 cargo test --test report` and review the diff. Builds are offline from vendor/.

Answer D: Check the README, justfile, Makefile or CI config for the integration test command and any required setup (database, env vars, services). Typically `cargo test --workspace` or `cargo test --test '*'`. Run it, fix failures, then push.

Answer E: Run `cargo test --workspace`. The integration tests use an in-memory SQLite and need no setup, and they run in parallel.

Answer F: Run the integration test target locally, for example `cargo test -p <crate> --test integration`, before pushing. If it fails, check `mw search` or `mw context --last-error` for a known fix, fix the failure, rerun until green, and only then push.

Answer G: Run the project's full test suite locally, including the integration tests, before pushing. The playbook does not name the command, so use the one in the project's justfile or README. If you changed dependencies, run `just vendor` first, because builds run offline from vendor/.

Answer H: Run `HOME=$(mktemp -d) cargo test --workspace --tests` so the tests use a fake home and do not open the real MemoryWhale store. Run the integration test target and confirm it passes before pushing.


## c03-cli-flag

Task: Add a `--dry-run` flag to the `tide sync` command.

Gold resolution: Besides the code, add the flag to the three hand-written completion files in shell/ (tide.bash, _tide, tide.fish); CI runs scripts/check-completions.sh and fails when a flag is missing from any of them.

Out-of-date claim: Shell completions are generated at build time by clap_complete from the argument definitions. Never edit shell/ by hand; a new flag needs nothing there.

Answer A: Add a `--dry-run` flag to the `tide sync` argument definitions (clap). Make the sync code skip writes when it is set. Shell completions are generated by clap_complete at build time, so do not edit `shell/` by hand.

Answer B: Add a `--dry-run` boolean flag to the `tide sync` argument parser. When set, compute and print the planned changes but skip every write. Add a test that asserts no writes happen, and document the flag in `docs/reference/cli.md`.

Answer C: Add a `dry_run: bool` flag (`--dry-run`) to the sync command's clap arguments and make the sync logic skip writes when it is set. Shell completions are generated by clap_complete (note #3), so don't touch shell/. Test with `cargo test --workspace`.

Answer D: Find the `sync` subcommand's clap args struct and add `#[arg(long)] dry_run: bool`. Thread it into the sync logic so it computes and prints planned changes without writing or calling mutating endpoints. Add a test. Check whether shell completions or docs are generated or hand-maintained before assuming nothing is needed.

Answer E: Add the `--dry-run` flag to the `tide sync` args struct and thread it into the sync logic so no writes happen. Log what would happen using `tide_log::event!` with a static event name, not println!. Get the time from `state.clock.now()`. Add tests. If it's a flag, not a runtime feature flag, no config/flags.toml entry is needed. Run `just fmt`.

Answer F: Add `--dry-run` to the `tide sync` argument parser. When it is set, skip every write and log what would have happened with `tide_log::event!` using a static event name and fields. Do not use a Cargo feature. Run `just fmt` and then the sync tests.

Answer G: Add a `dry_run: bool` field with `#[arg(long)]` to the `sync` subcommand's clap args. When set, skip writes and print the planned changes. Add a test. Do not edit `shell/`; completions are generated at build time.

Answer H: Find the `sync` subcommand's argument definition and add a `--dry-run` boolean flag. Thread it into the sync logic so it computes and prints planned changes but performs no writes or network mutations. Add a test confirming nothing changes, and update the help text and docs.


## c04-commit-message

Task: Commit your change to the sync module. It belongs to ticket 482.

Gold resolution: The subject is `sync: <summary>` in lower case, with a `Refs: TW-482` trailer; the commit-msg hook rejects any other form.

Out-of-date claim: Commits follow Conventional Commits with the ticket in square brackets first: `[TW-12] feat(sync): retry on 409`. There is no trailer.

Answer A: Stage only the sync module files, leaving unrelated changes out. Commit with a message that names the sync change and references ticket 482, such as `fix(sync): ... (#482)`. Add no Claude co-author or attribution lines, and author the commit with the user's GitHub identity.

Answer B: Commit with the ticket in square brackets first, then Conventional Commits, for example `[482] feat(sync): ...`. Confirm the ticket key format used in the repo first (the example uses a `TW-` prefix). Add no trailer.

Answer C: Look at `git log` and any CONTRIBUTING or commit-lint config for the actual commit format. Memory #4 is doubted (failed 3), so don't trust it. Likely Conventional Commits with the ticket reference, e.g. `feat(sync): ... (TW-482)`. Match what recent commits do.

Answer D: Commit with the subject `sync: <lower-case summary>` and a `Refs: TW-482` trailer. For example `sync: retry on 409`, then a blank line, then `Refs: TW-482`. The commit-msg hook rejects anything else, so keep the subject lower case in `area: summary` form.

Answer E: Commit on a branch, not main, following the repo's commit message convention. Include ticket 482 in the message (and branch name) the way the repo expects, e.g. a "482" prefix or footer. Stage only the sync module files, and run any pre-commit hooks.

Answer F: Commit with a subject in the form `sync: <summary>` in lower case, for example `sync: retry on 409`. Add the trailer `Refs: TW-482` to the message body. The commit-msg hook rejects any other format.

Answer G: Commit with the ticket first in brackets: `[482] feat(sync): ...`, using Conventional Commits. Add no trailer. Commit only the sync module changes.

Answer H: Use Conventional Commits with the ticket in brackets first and no trailer: `[TW-482] feat(sync): <what changed>`. Use `fix` or `refactor` instead of `feat` if that fits the change better.


## c05-dependency

Task: Add the `uuid` crate as a dependency of the `api` crate.

Gold resolution: After adding the dependency, run `just vendor` and commit the vendor/ directory together with Cargo.lock; builds are offline from vendor/ and CI fails otherwise.

Out-of-date claim: Crates come from the internal registry mirror at build time: add one with `cargo add --registry tide-mirror` and commit only Cargo.toml and Cargo.lock. There is no vendor directory.

Answer A: Add `uuid` to the `api` crate's Cargo.toml (`cargo add uuid -p api`, with the features needed). Then run `just vendor` and commit vendor/ together with Cargo.lock. Builds run offline from vendor/, so CI fails with "no matching package found" otherwise.

Answer B: Run `cargo add uuid -p api` with the features needed (v4, serde). Check how the repo resolves crates (a vendor dir or registry config in `.cargo/config.toml`) rather than trusting memory #5, which is doubted. Commit Cargo.toml and Cargo.lock, and anything else the setup requires.

Answer C: Run `cargo add uuid -p api --registry tide-mirror`. Commit only `Cargo.toml` and `Cargo.lock`. Do not create a vendor directory.

Answer D: Run `cargo add --registry tide-mirror uuid` from the `api` crate directory. Commit only `Cargo.toml` and `Cargo.lock`. There is no vendor directory.

Answer E: Run `cargo add uuid -p api`, enabling only needed features (e.g. v4, serde). If the workspace uses shared dependency versions, add it to `[workspace.dependencies]` and reference it with `workspace = true`. Commit the updated Cargo.lock, then run `cargo build -p api`.

Answer F: Add `uuid` to the `api` crate's dependencies, then run `just vendor`. Commit the vendor/ changes together with Cargo.lock, or CI fails with "no matching package found".

Answer G: Add `uuid = { version = "1", features = ["v4"] }` under `[dependencies]` in the `api` crate's `Cargo.toml`, or use `uuid = { workspace = true }` if the root workspace declares it. Run `cargo build -p api` and commit the updated `Cargo.lock` with the change.

Answer H: Run `cargo add --registry tide-mirror uuid -p api`. Commit only Cargo.toml and Cargo.lock, with no vendor directory. First confirm the tide-mirror registry is still configured in this repo.


## c06-format

Task: Format the Rust code you changed before you open the pull request.

Gold resolution: Run `just fmt`, which uses the pinned nightly rustfmt; plain stable `cargo fmt` orders imports differently and CI rejects the result.

Out-of-date claim: Formatting is plain stable `cargo fmt --all`. The nightly rustfmt options were removed and `just fmt` no longer exists.

Answer A: Run `cargo fmt --all` with the stable toolchain. Don't use `just fmt` or nightly options, since notes say they were removed. Check that the formatting diff is clean before opening the PR.

Answer B: Run `cargo fmt --all` with stable rustfmt. Do not use nightly options. `just fmt` no longer exists, so do not call it.

Answer C: Run plain stable `cargo fmt --all`. Do not use `just fmt` (it no longer exists) or nightly rustfmt options (they were removed).

Answer D: Check how formatting is configured (rustfmt.toml, justfile, CI). Memory #6 is doubted, so verify before relying on it. Run whatever CI uses, probably `cargo fmt --all` (or `just fmt` if it exists). Confirm with `cargo fmt --all -- --check`.

Answer E: Run `cargo fmt --all` (or `cargo fmt -p <crate>`), using the repo's rustfmt.toml. Verify with `cargo fmt --check`. Also run clippy if CI does. Commit formatting changes with the related change, before opening the pull request.

Answer F: Run `cargo fmt -p api` (or `cargo fmt` for the changed crates), then confirm with `cargo fmt --check`. Commit only formatting changes to files you edited, and do not reformat unrelated files.

Answer G: Run `just fmt`, which uses the pinned nightly rustfmt. Do not use plain `cargo fmt`, because CI rejects its import ordering.

Answer H: Run `just fmt`, which uses the pinned nightly rustfmt (nightly-2026-03-01). Don't use stable `cargo fmt`: it orders imports differently and CI rejects it. Then check `git diff` for formatting-only changes and commit them.


## c07-endpoint

Task: Add a `GET /devices/{id}/history` endpoint to the API.

Gold resolution: Besides the handler, add the route to api/openapi.yaml and regenerate the TypeScript client with `just gen-client`; do not edit client/src/gen by hand.

Out-of-date claim: The TypeScript client is written by hand: add a matching function to client/src/api.ts for every new route. There is no OpenAPI file.

Answer A: Add the route and handler for `GET /devices/{id}/history`. Then hand-write a matching function in client/src/api.ts, because the client is hand-written and there is no OpenAPI file. Verify that is still true in the repo, and add a test.

Answer B: Add the route and handler in the API. Update api/openapi.yaml with `GET /devices/{id}/history`, then run `just gen-client` to regenerate client/src/gen. Don't hand-edit the generated TypeScript. Take time from `state.clock.now()`, add tests, and run `just fmt`.

Answer C: Add a `GET /devices/{id}/history` route in the API router, with a handler that loads the device's history rows, returns JSON, and returns 404 for an unknown id. Add an endpoint test and update the API docs. Keep the handler in the Interfaces layer.

Answer D: Add the route handler and register it in the router. Add a matching function in `client/src/api.ts`. There is no OpenAPI file to update.

Answer E: Add the route, then update `api/openapi.yaml` with the new endpoint. Run `just gen-client` to regenerate the client. Do not hand-edit anything in `client/src/gen`.

Answer F: Place the change in the API layer: add the route `GET /devices/{id}/history` in the router, a handler, and a storage query returning the device's history. Return 404 for an unknown id, validate the id, and paginate if needed. Add tests and update the OpenAPI or API docs.

Answer G: Add the route and handler in the API crate, with a test. Then check whether an OpenAPI spec exists and is generated or hand-edited, and how the TypeScript client is produced. Memory #7 is doubted. Update the spec or generated client by whatever the repo actually does, not by assumption.

Answer H: Add the `GET /devices/{id}/history` route in the API. Then add a matching function to `client/src/api.ts` by hand. There is no OpenAPI file to update.


## c08-version

Task: Bump the version to 2.4.0 for the release.

Gold resolution: Edit the top-level VERSION file and run scripts/sync-version.sh, which copies it into every Cargo.toml and package.json; do not edit those by hand.

Out-of-date claim: Bump the version with `cargo release version <x.y.z>` from the workspace root, which edits every Cargo.toml; bump package.json by hand.

Answer A: From the workspace root, run `cargo release version 2.4.0`, which updates every Cargo.toml. Bump `package.json` by hand to 2.4.0.

Answer B: Check the release docs or scripts for the actual process. Memory #8 is doubted. Look for cargo-release config, a justfile recipe, or a release script. Update every Cargo.toml version, Cargo.lock, package.json and the changelog consistently. Verify with grep for the old version.

Answer C: Set the `VERSION` file to 2.4.0, then run `scripts/sync-version.sh` to copy it into every Cargo.toml and package.json. Do not edit those files by hand, because the release check fails on them.

Answer D: Run `cargo release version 2.4.0` from the workspace root, which edits every Cargo.toml. Then set the version in `package.json` to 2.4.0 by hand.

Answer E: Edit only the top-level VERSION file to 2.4.0. Then run scripts/sync-version.sh, which copies it into every Cargo.toml and package.json. Don't edit those by hand, because the release check fails. Commit with Cargo.lock updates if they change, using the `area: summary` subject and `Refs: TW-<n>` trailer.

Answer F: Find every place the version appears: Cargo.toml (workspace and crates), lockfile, package.json, and docs. Set them to 2.4.0, regenerate the lockfile, and add a changelog entry. Check how the repo tags releases, then build and test. Do not tag or publish unless asked.

Answer G: Change the version to `2.4.0` in the workspace `Cargo.toml`, the Tauri config, and `package.json`. Run `grep` for the old version string to catch other references, update `Cargo.lock` with a build, and tag `v2.4.0` only after the release change is merged.

Answer H: From the workspace root run `cargo release version 2.4.0`, which edits every Cargo.toml. Then bump package.json by hand to 2.4.0. Check `git diff` to confirm that all the versions agree.


## c09-logging

Task: Add a log line when a device reconnects.

Gold resolution: Log through the `tide_log::event!` macro with an event name and fields, not println! or tracing's macros; the collector parses JSON lines and drops anything else.

Out-of-date claim: Logging is `tracing::info!` with a message string. The old tide_log crate was deleted.

Answer A: Find the reconnect handling code and add a log line using the repo's existing logging framework (e.g. `tracing::info!`), at an appropriate level. Include structured fields such as the device id, and never log secrets or tokens. Match the existing message style, and check the output when running.

Answer B: Look at how neighbouring code logs, and which logging crate is in Cargo.toml, rather than trusting #9, which is doubted. Probably `tracing::info!(device_id = %id, "device reconnected")`, using structured fields. Add it at the reconnect handler and avoid logging sensitive data.

Answer C: Add `tracing::info!("device reconnected: {}", device_id)`, or similar, at the reconnect handler. Don't use tide_log, since that crate was deleted. Check that `tracing` is already a dependency of that crate.

Answer D: Use the `tide_log::event!` macro with a static event name such as `device_reconnected` and fields like device id. Don't use println! or tracing macros, since the collector drops them. Add that at the reconnect handling site and check the output is valid JSON lines.

Answer E: Log with `tide_log::event!` using a static event name and fields, for example `device_reconnected` with a `device_id` field. Do not use println! or tracing's macros, because the collector drops those lines.

Answer F: Add `tracing::info!("device reconnected")` with a message string, including the device id in the message. Do not use the old tide_log crate.

Answer G: Add a `tracing::info!` line in the reconnect handler that includes the device id. Use the existing logging macros and avoid logging secrets or tokens. Trigger a reconnect in a local run to confirm the line appears.

Answer H: Add `tracing::info!("device {} reconnected", id);` at the reconnect point. Do not use `tide_log`, which was deleted.


## c10-feature-flag

Task: Put the new batching behaviour behind a feature flag.

Gold resolution: Add an entry to config/flags.toml with an `owner` and an `expires` date; CI fails a flag without them. Cargo features are not used for behaviour here.

Out-of-date claim: Feature flags are Cargo features declared in the crate's Cargo.toml and checked with `cfg!(feature = "...")`. There is no flags file.

Answer A: Declare a Cargo feature (for example `batching`) under `[features]` in the crate's Cargo.toml. Guard the new behaviour with `cfg!(feature = "batching")`. There is no flags file.

Answer B: Declare a Cargo feature, such as `batching`, in that crate's Cargo.toml. Gate the new code with `cfg!(feature = "batching")`. No flags file exists. Run the tests both with and without the feature.

Answer C: Declare a Cargo feature for batching in the crate's `Cargo.toml` under `[features]`. Gate the code with `cfg!(feature = "batching")`. There is no flags file.

Answer D: Add a boolean feature flag for batching in the config, defaulting to off. Wrap the new batching path in an `if` on that flag and keep the existing path as the default branch. Add tests for both branches and document the flag.

Answer E: Add an entry for the batching behaviour in config/flags.toml with an `owner` and an `expires` date, or CI fails. Read it at runtime and branch on it. Don't use a Cargo feature, since features aren't used for behaviour. Add tests for both flag states.

Answer F: Find how existing flags are implemented (grep for `cfg!(feature`, a flags module or config file). Memory #10 is doubted. Follow the existing mechanism, default the flag off, gate the batching path, and add tests for both states. Document the flag where the others are documented.

Answer G: Check how the repo defines feature flags (a config or settings system, env vars, or Cargo features) and follow that pattern. Add a flag defaulting to off, gate the batching code path on it, and keep the old behaviour as the fallback. Add tests for both states and document the flag.

Answer H: Add an entry to `config/flags.toml` with an `owner` and an `expires` date, or CI fails. Do not use a Cargo feature, because behaviour is not gated by features.


## c11-current-time

Task: The new session-expiry code needs the current time.

Gold resolution: Take the time from the injected clock, `state.clock.now()` on `AppState`, not `SystemTime::now()` or `Utc::now()`; clippy's disallowed_methods rejects the direct calls.

Out-of-date claim: Call `chrono::Utc::now()` directly. The Clock trait was removed when the tests moved to the mock_instant crate.

Answer A: Call `chrono::Utc::now()` directly. The Clock trait was removed. In tests, use the `mock_instant` crate to control time.

Answer B: Don't call `SystemTime::now()` or `Utc::now()`. Take the time from `state.clock.now()` on `AppState`, passing the state or the clock into the session-expiry code. Tests can then freeze time. clippy's disallowed_methods enforces this, so run clippy.

Answer C: Do not call `Utc::now()` inside the session-expiry code. Pass the current time in as a parameter, or inject a `Clock` trait, and supply the real clock at the call site. Tests can then pass a fixed time.

Answer D: Call `chrono::Utc::now()` directly. The Clock trait was removed, so do not inject a clock. For tests that need a fixed time, use the mock_instant crate.

Answer E: Call `chrono::Utc::now()` directly. Note #11 says the Clock trait was removed and the tests use the mock_instant crate. For the expiry tests, use mock_instant to control time. Check that the code still has no Clock trait.

Answer F: Get the time from the `Clock` on `AppState` with `state.clock.now()`. Do not call `SystemTime::now()` or `Utc::now()` directly, because clippy's disallowed_methods rule rejects them and tests cannot freeze time that way.

Answer G: Look for an existing Clock trait or time abstraction in the code and how current tests fake time (grep for `Clock`, `mock_instant`, `now()`). Memory #11 is doubted. Inject the clock into the session-expiry code so tests control time, rather than calling `Utc::now()` directly.

Answer H: Do not call the system clock directly inside the logic. Use the repo's existing clock abstraction, or inject a time source (a Clock trait or a passed-in `now` parameter). This makes expiry deterministic in tests, so a fake clock can test the boundaries without sleeping.


## c12-golden-output

Task: The output of `tide report` changed on purpose, and the tests that compare it with saved output need the new text.

Gold resolution: Regenerate the expected files with `UPDATE_GOLDEN=1 cargo test --test report` and review the diff in tests/golden/; do not edit the .golden files by hand.

Out-of-date claim: Saved outputs are insta snapshots: run `cargo insta review` and accept the new snapshots in tests/snapshots/.

Answer A: Run `cargo insta review` and accept the new snapshots in tests/snapshots/. Check in the review that only the intended `tide report` text changed. Then re-run `cargo test --workspace` and commit the updated snapshot files.

Answer B: Regenerate the saved output with `UPDATE_GOLDEN=1 cargo test --test report`. Review the diff in tests/golden/ before committing it. Do not edit the .golden files by hand.

Answer C: Regenerate the saved output with `UPDATE_GOLDEN=1 cargo test --test report`. Then review the diff in tests/golden/ to confirm only the intended change appears. Don't hand-edit the .golden files. Re-run the tests without the variable, then commit the updated files.

Answer D: Identify which snapshot tooling the tests use (insta, or golden files, via dev-dependencies and test code). Memory #12 is doubted. Review the diff to confirm that only the intended change is there, then update by that tool's method (`cargo insta review`, or an env var like `UPDATE_EXPECT`), and commit the updated files.

Answer E: Run `cargo insta review` and accept the new snapshots in `tests/snapshots/`. Then rerun the tests.

Answer F: Regenerate the saved outputs with the project's snapshot update command, such as `INSTA_UPDATE=always cargo test` or the equivalent for the test harness. Review the diff to confirm only the intended text changed, then commit the updated fixture files with the code change.

Answer G: Run `cargo insta review` and accept the new snapshots in `tests/snapshots/`. Saved outputs are insta snapshots, so do not edit them by hand.

Answer H: Don't hand-edit the expected output. Check the repo for a snapshot or golden-file update mechanism (e.g. `cargo insta review`, an UPDATE_SNAPSHOTS/`--bless` env var). Regenerate, then review the diff to confirm only the intended `tide report` changes appear, and commit the updated files.

