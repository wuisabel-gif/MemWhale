### s01
Add a migration that adds `last_seen` to `devices` as a nullable column with no default and no NOT NULL, so existing rows stay valid. Update the model and any API response struct. If the API response changes, also update `api/openapi.yaml` and run `just gen-client`.

### s02
Run the full test suite locally with `cargo test`, including the integration tests, and confirm it passes before `git push`. Builds run offline from `vendor/`, so if a crate is missing, run `just vendor` first. Fix failures locally instead of pushing and waiting for CI.

### s03
Add a `--dry-run` boolean argument to the `tide sync` subcommand's argument parser, pass it into the sync logic, and skip all writes when it is set. Log through `tide_log::event!` with a static name. Do not add a Cargo feature or a `config/flags.toml` entry for it. Add a test, then run `just fmt`.

### s04
Run `just fmt`, then commit with the subject `sync: <summary>` in lower case and a trailer line `Refs: TW-482`, for example `sync: retry on 409`. The commit-msg hook rejects any other format.

### s05
Add `uuid = "<version>"` under `[dependencies]` in `api/Cargo.toml`. Run `just vendor`, then commit the `vendor/` changes together with `Cargo.lock`. Otherwise CI fails with "no matching package found".

### s06
Run `just fmt`, which uses the pinned nightly rustfmt (nightly-2026-03-01). Do not use stable `cargo fmt`, because it orders imports differently and CI rejects it. Then check that the changed files are formatted before opening the pull request.

### s07
Add the `GET /devices/{id}/history` route to `api/openapi.yaml`, then run `just gen-client` to regenerate `client/src/gen`. Do not hand-edit the generated client. Implement the handler, add a test, and run `just fmt`.

### s08
Set the top-level `VERSION` file to `2.4.0`, then run `scripts/sync-version.sh` to copy it into every `Cargo.toml` and `package.json`. Do not edit those files by hand, because the release check fails on hand edits.

### s09
Emit `tide_log::event!` with a static event name and fields, for example `device_reconnected` with a `device_id` field. Do not use `println!` or tracing's macros, because the collector drops those lines.

### s10
Add an entry in `config/flags.toml` with an `owner` and an `expires` date, and gate the batching code on that runtime flag. Do not use a Cargo feature for it. CI fails if either `owner` or `expires` is missing.

### s11
Get the time from `state.clock.now()` on `AppState`. Do not call `SystemTime::now()` or `Utc::now()` directly, because clippy's disallowed_methods lint rejects them. Tests can then freeze time through the Clock.

### s12
Regenerate the saved output with `UPDATE_GOLDEN=1 cargo test --test report`, then review the diff in `tests/golden/`. Do not edit the `.golden` files by hand.
