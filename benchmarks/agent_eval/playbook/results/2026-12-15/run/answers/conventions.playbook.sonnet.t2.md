### s01
Nothing in the notes covers schema or migrations. Check how existing migrations are written in the repo, add a migration that adds a nullable `last_seen` column, and update the model and queries. Run the tests. If the migration tooling is unclear, look at earlier migrations first.

### s02
The notes don't say how to run integration tests. Look for a justfile or CI config for the command, probably `just test` or `cargo test`. Builds run offline from vendor/, so no network is needed. If a test fails on report output, see s12 for the golden regeneration step.

### s03
Add `--dry-run` to the `tide sync` args and skip the writes when it is set. Log what would happen with `tide_log::event!` using a static event name and fields, not println!. If you add a flag entry in config/flags.toml, give it an `owner` and an `expires` date. Add tests.

### s04
Write the subject as `sync: <summary>` in lower case, for example `sync: add retry on timeout`. Add a trailer line `Refs: TW-482`. The commit-msg hook rejects anything else, so check the format before committing.

### s05
Add `uuid` to the `api` crate's Cargo.toml. Builds are offline, so run `just vendor`, then commit vendor/ together with Cargo.lock. Otherwise CI fails with 'no matching package found'. Check the notes against the repo first.

### s06
Run `just fmt`. It uses the pinned nightly rustfmt (nightly-2026-03-01). Do not use stable `cargo fmt`: it orders imports differently and CI rejects it. Commit the formatted result before opening the pull request.

### s07
Add the route in code, then update api/openapi.yaml with `GET /devices/{id}/history`. Run `just gen-client` to regenerate client/src/gen. Do not hand edit the generated TypeScript. Commit the spec, the server code and the regenerated client together. Add tests.

### s08
Edit only the top-level VERSION file, setting it to 2.4.0. Then run scripts/sync-version.sh to copy it into every Cargo.toml and package.json. Do not edit those by hand, because the release check fails. Commit all the changed files.

### s09
Use `tide_log::event!` with a static event name such as "device_reconnected" and fields like the device id. Do not use println! or tracing macros, because the collector drops them. Take any timestamp from `state.clock.now()`, not `SystemTime::now()`.

### s10
Add an entry to config/flags.toml for the batching flag. Give it an `owner` and an `expires` date, or CI fails. Read the flag at runtime. Do not use a Cargo feature, because features are not used for behaviour. Default the flag to off.

### s11
Use the `Clock` on `AppState`: call `state.clock.now()`. Never call `SystemTime::now()` or `Utc::now()`, because clippy's disallowed_methods flags them. Tests can then freeze time. Pass the state or the clock into the session-expiry code. Write a test with a frozen clock.

### s12
Regenerate the expected outputs with `UPDATE_GOLDEN=1 cargo test --test report`. Review the diff in tests/golden/ to confirm only the intended changes are there. Do not edit the .golden files by hand. Commit the updated files.
