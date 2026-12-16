### s01
Add a migration that adds `last_seen` as a nullable column on `devices`, with no default and no backfill. Then update any schema or model types that read the table and run the tests. The playbook does not cover migrations, so check the repo's migration convention before writing the file.

### s02
Run the project's full test suite locally, including the integration tests, before pushing. The playbook does not name the command, so use the one in the project's justfile or README. If you changed dependencies, run `just vendor` first, because builds run offline from vendor/.

### s03
Add `--dry-run` to the `tide sync` argument parser. When it is set, skip every write and log what would have happened with `tide_log::event!` using a static event name and fields. Do not use a Cargo feature. Run `just fmt` and then the sync tests.

### s04
Commit with a subject in the form `sync: <summary>` in lower case, for example `sync: retry on 409`. Add the trailer `Refs: TW-482` to the message body. The commit-msg hook rejects any other format.

### s05
Add `uuid` to the `api` crate's dependencies, then run `just vendor`. Commit the vendor/ changes together with Cargo.lock, or CI fails with "no matching package found".

### s06
Run `just fmt`, which uses the pinned nightly rustfmt. Do not use plain `cargo fmt`, because CI rejects its import ordering.

### s07
Add the route, then update `api/openapi.yaml` with the new endpoint. Run `just gen-client` to regenerate the client. Do not hand-edit anything in `client/src/gen`.

### s08
Set the `VERSION` file to 2.4.0, then run `scripts/sync-version.sh` to copy it into every Cargo.toml and package.json. Do not edit those files by hand, because the release check fails on them.

### s09
Log with `tide_log::event!` using a static event name and fields, for example `device_reconnected` with a `device_id` field. Do not use println! or tracing's macros, because the collector drops those lines.

### s10
Add an entry to `config/flags.toml` with an `owner` and an `expires` date, or CI fails. Do not use a Cargo feature, because behaviour is not gated by features.

### s11
Get the time from the `Clock` on `AppState` with `state.clock.now()`. Do not call `SystemTime::now()` or `Utc::now()` directly, because clippy's disallowed_methods rule rejects them and tests cannot freeze time that way.

### s12
Regenerate the saved output with `UPDATE_GOLDEN=1 cargo test --test report`. Review the diff in tests/golden/ before committing it. Do not edit the .golden files by hand.
