### s01
Find how migrations are done in the repo (migrations directory, ORM or SQL files). Add a new numbered migration: `ALTER TABLE devices ADD COLUMN last_seen TIMESTAMP NULL;` plus a down migration. Update the Device model/struct to `Option<DateTime>`, then run migrations and tests.

### s02
Check the README, justfile, Makefile, or CI config for the integration test command and any required services (database, env vars). Start those, then run it, likely `cargo test --test '*'` or the documented target. Fix failures before pushing.

### s03
Look at the `sync` subcommand's clap argument struct and add `#[arg(long)] dry_run: bool`. Thread it into the sync logic so it skips writes and only reports planned actions. Add a test. Check whether completions or docs are generated or hand-maintained, and update them if needed.

### s04
Check recent `git log` for the commit message convention, plus CONTRIBUTING and any commit hooks or config. Memory #4 claims `[TW-12]` prefix style but is doubted, so confirm it against history. Follow the pattern actually used, e.g. `feat(sync): ...` with ticket 482 included as the history shows.

### s05
Run `cargo add uuid -p api` (with needed features like `v4`). Check .cargo/config.toml and Cargo.toml for a registry or vendor setup before assuming the doubted mirror claim in #5. Commit Cargo.toml and Cargo.lock, plus vendor changes if a vendor directory exists. Build to verify.