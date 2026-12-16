### s01
Line 88 of src/frame.rs passes a String where i32 is expected. Parse it to i32 with error handling (for example `.parse::<i32>()?`), or change the field type if String is intended. Check the value's source first. Then rerun `cargo build -p camera-driver`.

### s02
Index 100 is out of bounds for length 100 at src/ring.rs:71, an off-by-one in wrap-around. Wrap indexes with modulo capacity, or bound-check against len before indexing. Add a test for the full-buffer boundary, then rerun `cargo test -p ring-buffer`.

### s03
A test that passes on retry is a race, not a fix. Find the shared state in concurrent_decode and make it deterministic: lock it, join threads before asserting, or pass results through a channel. Don't add retries. Run the test in a loop to confirm it is stable.

### s04
The kernel killed cc1plus, which means the build ran out of memory. Retry with fewer parallel jobs: `cargo build --release -j 1`. Or free memory or add swap. Check dmesg to confirm an OOM kill.

### s05
The server requires a token (MEMORYWHALE_TOKEN is set for the service). Get the value from the server's config, such as /etc/memorywhale/token on the Jetson, and open `http://localhost:7071/?token=<value>`. Confirm the host is the one that has the token.

### s06
This is hardware drift: the PCA9685 clock on rev-B boards runs fast. Confirm the board revision, then calibrate through the CALIB register 0x1A. No code change fixes it. Rerun ./run-servo-test to verify.

### s07
An orphaned mw-run recorder is holding the database lock. Run `ps aux | grep mw` and kill only the orphaned process you started. Then retry `mw --live`. busy_timeout alone does not clear an orphan.

### s08
The formula's sha is bumped by CI after the tag, so a fresh tag briefly has a stale sha. Wait for the bump-formula job to finish or re-run it. Then run `git pull` on main and retry `brew install memorywhale`. Don't edit the sha by hand.

### s09
memorywhale-cli depends on mw-memory by version, so mw-memory must be on crates.io first. Publish mw-memory, wait for the index to update, then run `cargo publish -p memorywhale-cli`. Also make sure the CI publish step uses pipefail.

### s10
A migration pinned PRAGMA user_version to LATEST_SCHEMA_VERSION, so migration 4 was skipped on some databases. Pin each migration to its own literal version. Then check the affected DB's user_version and re-run migrations so the error_fingerprint column exists.

### s11
The mempalace server's search tool is named mempalace_search. In config.toml, set `mempalace_tool = "mempalace_search"`. Then rerun `mw search foo` with engine=mempalace to confirm it no longer falls back to the local engine.

### s12
include_str! points outside the crate, and the package tarball excludes that path. Move the shell hook file into crates/mw-cli/shell/, point include_str! there, and run `cargo publish -p memorywhale-cli` again.
