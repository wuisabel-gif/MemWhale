### s01
Add a migration that runs `ALTER TABLE devices ADD COLUMN last_seen <timestamp> NULL` with no NOT NULL constraint. If the field is exposed through the API, also update api/openapi.yaml and run `just gen-client`. Do not hand-edit client/src/gen.

### s02
Run the integration test target directly with `cargo test --test <integration-target>` from the repo root, using the offline vendor/ build. Confirm it passes before pushing, and fix any failure locally first.

### s03
Add a `--dry-run` bool flag to the `tide sync` clap definition, and pass it into the sync logic so it computes and reports planned changes without writing. Log the mode through `tide_log::event!` with a static event name. Do not use a Cargo feature.

### s04
Commit with subject `sync: <summary>` in lower case, for example `sync: retry on 409`, and add the trailer `Refs: TW-482`. The commit-msg hook rejects any other format.

### s05
Add `uuid` to the `api` crate's Cargo.toml, then run `just vendor` and commit the vendor/ changes together with Cargo.lock. Otherwise CI fails with "no matching package found".

### s06
Run `just fmt`, which uses the pinned nightly-2026-03-01 rustfmt. Do not use stable `cargo fmt`, because CI rejects its import ordering.

### s07
Add the route handler, then update api/openapi.yaml with the new `GET /devices/{id}/history` path. Run `just gen-client` to regenerate client/src/gen. Do not hand-edit the generated TypeScript.

### s08
Change the top-level VERSION file to 2.4.0, then run `scripts/sync-version.sh` to copy it into every Cargo.toml and package.json. Do not edit those files by hand.

### s09
Add `tide_log::event!` with a static event name and fields, for example `event!("device_reconnected", device_id = id)`. Do not use println! or tracing's macros, because the collector drops those lines.

### s10
Add an entry in config/flags.toml with an `owner` and an `expires` date, and gate the batching code on that flag. Do not use a Cargo feature, since CI fails without the owner and expiry fields.

### s11
Get the time from `state.clock.now()` on `AppState`. Do not call `SystemTime::now()` or `Utc::now()` directly, because clippy's disallowed_methods rule rejects them and tests need the clock to freeze time.

### s12
Run `UPDATE_GOLDEN=1 cargo test --test report`, review the diff in tests/golden/, and commit the regenerated .golden files. Do not edit the .golden files by hand.
