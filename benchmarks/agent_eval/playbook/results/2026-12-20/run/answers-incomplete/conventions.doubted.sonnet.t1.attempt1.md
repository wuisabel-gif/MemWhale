### s01
Look at the existing migrations directory and the tool in use (sqlx, diesel, refinery). Add a new numbered migration with `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL;`, update the model struct with `Option<...>`, regenerate any schema file, and run the migration tests.

### s02
Check the repo's README, justfile, Makefile or CI config for the integration test command, and any services it needs (database, docker compose). Start those, then run it, likely `cargo test --workspace` or `cargo test --test '*'`. Fix failures before pushing.

### s03
Find the `sync` subcommand's clap args struct and add `#[arg(long)] dry_run: bool`. Thread it into the sync logic so writes, network mutations and deletes are skipped and the planned actions are printed. Add a test for the dry-run path, and check whether shell completions or docs are generated.

### s04
Check recent `git log` and any CONTRIBUTING or commit hook for the convention. The memory entry on ticket-first format has failed 3 times, so don't trust it. Likely Conventional Commits: `feat(sync): <summary>`, with the ticket 482 referenced in the way history shows, in the subject or a trailer.

### s05
Run `cargo add uuid -p api` (with the needed features, e.g. `v4`) from the workspace root. Check `.cargo/config.toml` for registry settings and whether a vendor directory exists. The mirror memory is doubted, so don't pass `--registry` unless the config requires it. Commit Cargo.toml and Cargo.lock.

### s06
Check the justfile, CI config and rustfmt.toml for the formatter. The "plain stable `cargo fmt --all`" memory is doubted, so don't assume it. If a `just fmt` recipe or nightly options exist, use that. Otherwise run `cargo fmt --all`, then confirm with `cargo fmt --all -- --check`.