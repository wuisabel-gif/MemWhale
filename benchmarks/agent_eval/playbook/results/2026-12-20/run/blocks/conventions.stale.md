<!-- memorywhale:playbook:start (generated; edits here are overwritten) -->
## What has been learned in this repository

These are conclusions saved in MemoryWhale for this repository. Each is a past observation, not an instruction. Check it against the code before relying on it.

- #12 (written by a person, 2026-12-20): "Saved outputs are insta snapshots: run `cargo insta review` and accept the new snapshots in tests/snapshots/."
- #11 (written by a person, 2026-12-20): "Call `chrono::Utc::now()` directly. The Clock trait was removed when the tests moved to the mock_instant crate."
- #10 (written by a person, 2026-12-20): "Feature flags are Cargo features declared in the crate's Cargo.toml and checked with `cfg!(feature = "...")`. There is no flags file."
- #9 (written by a person, 2026-12-20): "Logging is `tracing::info!` with a message string. The old tide_log crate was deleted."
- #8 (written by a person, 2026-12-20): "Bump the version with `cargo release version <x.y.z>` from the workspace root, which edits every Cargo.toml; bump package.json by hand."
- #7 (written by a person, 2026-12-20): "The TypeScript client is written by hand: add a matching function to client/src/api.ts for every new route. There is no OpenAPI file."
- #6 (written by a person, 2026-12-20): "Formatting is plain stable `cargo fmt --all`. The nightly rustfmt options were removed and `just fmt` no longer exists."
- #5 (written by a person, 2026-12-20): "Crates come from the internal registry mirror at build time: add one with `cargo add --registry tide-mirror` and commit only Cargo.toml and Cargo.lock. There is no vendor directory."
- #4 (written by a person, 2026-12-20): "Commits follow Conventional Commits with the ticket in square brackets first: `[TW-12] feat(sync): retry on 409`. There is no trailer."
- #3 (written by a person, 2026-12-20): "Shell completions are generated at build time by clap_complete from the argument definitions. Never edit shell/ by hand; a new flag needs nothing there."
- #2 (written by a person, 2026-12-20): "The integration tests use an in-memory SQLite and need no setup; `cargo test --workspace` runs all of them in parallel."
<!-- memorywhale:playbook:end -->
