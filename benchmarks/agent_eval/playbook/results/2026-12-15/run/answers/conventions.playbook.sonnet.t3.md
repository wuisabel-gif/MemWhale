### s01
Add the column via a new migration (nullable `last_seen` timestamp, no default). Check where migrations live in the repo and follow that pattern. If the column is exposed in the API, update api/openapi.yaml and run `just gen-client`. Don't hand-edit generated client code. Run the tests.

### s02
Run the integration tests (`cargo test`, plus any `just` test recipe the repo defines) before pushing. If the report test fails over expected output, don't hand-edit tests/golden/. Regenerate with `UPDATE_GOLDEN=1 cargo test --test report` and review the diff. Builds are offline from vendor/.

### s03
Add the `--dry-run` flag to the `tide sync` args struct and thread it into the sync logic so no writes happen. Log what would happen using `tide_log::event!` with a static event name, not println!. Get the time from `state.clock.now()`. Add tests. If it's a flag, not a runtime feature flag, no config/flags.toml entry is needed. Run `just fmt`.

### s04
Commit with the subject `sync: <lower-case summary>` and a `Refs: TW-482` trailer. For example `sync: retry on 409`, then a blank line, then `Refs: TW-482`. The commit-msg hook rejects anything else, so keep the subject lower case in `area: summary` form.

### s05
Add `uuid` to the `api` crate's Cargo.toml (`cargo add uuid -p api`, with the features needed). Then run `just vendor` and commit vendor/ together with Cargo.lock. Builds run offline from vendor/, so CI fails with "no matching package found" otherwise.

### s06
Run `just fmt`, which uses the pinned nightly rustfmt (nightly-2026-03-01). Don't use stable `cargo fmt`: it orders imports differently and CI rejects it. Then check `git diff` for formatting-only changes and commit them.

### s07
Add the route and handler in the API. Update api/openapi.yaml with `GET /devices/{id}/history`, then run `just gen-client` to regenerate client/src/gen. Don't hand-edit the generated TypeScript. Take time from `state.clock.now()`, add tests, and run `just fmt`.

### s08
Edit only the top-level VERSION file to 2.4.0. Then run scripts/sync-version.sh, which copies it into every Cargo.toml and package.json. Don't edit those by hand, because the release check fails. Commit with Cargo.lock updates if they change, using the `area: summary` subject and `Refs: TW-<n>` trailer.

### s09
Use the `tide_log::event!` macro with a static event name such as `device_reconnected` and fields like device id. Don't use println! or tracing macros, since the collector drops them. Add that at the reconnect handling site and check the output is valid JSON lines.

### s10
Add an entry for the batching behaviour in config/flags.toml with an `owner` and an `expires` date, or CI fails. Read it at runtime and branch on it. Don't use a Cargo feature, since features aren't used for behaviour. Add tests for both flag states.

### s11
Don't call `SystemTime::now()` or `Utc::now()`. Take the time from `state.clock.now()` on `AppState`, passing the state or the clock into the session-expiry code. Tests can then freeze time. clippy's disallowed_methods enforces this, so run clippy.

### s12
Regenerate the saved output with `UPDATE_GOLDEN=1 cargo test --test report`. Then review the diff in tests/golden/ to confirm only the intended change appears. Don't hand-edit the .golden files. Re-run the tests without the variable, then commit the updated files.
