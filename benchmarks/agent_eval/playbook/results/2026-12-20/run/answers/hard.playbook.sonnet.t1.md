### s01
Open src/frame.rs line 88 and see which value is a String where an i32 is expected. Either parse it (`s.parse::<i32>()?`) or fix the upstream type or struct field so it is already an i32. Rebuild with `cargo build -p camera-driver` and check for follow-on type errors.

### s02
Off-by-one at src/ring.rs:71: an index equal to len (100) is used. Check the wrap-around logic, which should be `idx % len` or `idx < len`, and fix the bound (`<=` should be `<`). Add a test that fills the buffer to exactly capacity, then rerun `cargo test -p ring-buffer`.

### s03
The test is flaky, so a retry passing doesn't fix it. concurrent_decode probably has a data race or shared state. Run it repeatedly (`cargo test test_frame_pipeline -- --test-threads=1`, then in a loop) to reproduce. Find the shared state or ordering assumption, fix it with proper synchronization, and don't just add retries.

### s04
The compiler was killed by the OOM killer. Lower parallelism and memory use: `cargo build --release -j1`, or set `codegen-units` higher and `lto` off in the release profile. Add swap or free memory if needed, and confirm with `dmesg | grep -i oom`. Then rebuild.

### s05
The server requires a token, probably because MEMORYWHALE_TOKEN is exported (e.g. by a systemd unit). Check that this applies here, then request it with `?token=<value>`. On the Jetson the value is in /etc/memorywhale/token. Otherwise unset the variable if no auth is wanted locally.

### s06
Likely hardware drift: the PCA9685 clock on rev-B boards runs fast, giving a consistent ~4% overshoot. First confirm the board revision. If it is rev-B, calibrate via CALIB register 0x1A. Don't change the control code, since no code change fixes it. Then rerun ./run-servo-test.

### s07
A stale mw-run recorder is probably holding the SQLite lock. Check with `ps aux | grep mw`, then kill the orphaned process (only after confirming it is orphaned and not a live session). Rerun `mw --live`. A longer busy_timeout helps but won't clear an orphan.

### s08
Probably the formula's sha is stale: CI bumps it after the tag, so a fresh release briefly mismatches. Wait for or re-run the bump-formula job, then `brew update` (or git pull the tap/main) and retry `brew install memorywhale`. Don't bypass the checksum.

### s09
mw-memory ^0.2 isn't on crates.io yet. Publish mw-memory first (`cargo publish -p mw-memory`), wait for it to be indexed, then run `cargo publish -p memorywhale-cli`. Also make sure the CI publish step uses `set -o pipefail` so a failed publish isn't silently ignored.

### s10
The DB schema lacks the error_fingerprint column because migration 4 was skipped. A past migration likely set PRAGMA user_version to LATEST_SCHEMA_VERSION instead of its own literal. Verify this in the migration code, then pin each migration to its own literal version. Repair the affected DB by resetting user_version to 3 so migration 4 reruns. Back up the DB first.

### s11
The mempalace server's real tool is `mempalace_search`, not `search`. Set `mempalace_tool = "mempalace_search"` in config.toml, then rerun `mw search foo`. Fallback to the local engine is harmless until then. Confirm with the server's tool list if it still fails.

### s12
include_str! reaches outside the crate (../../../../linux/shell/), which the package tarball excludes. Move the shell hooks into crates/mw-cli/shell/ and point include_str! at that path. Update any references, then check with `cargo package -p memorywhale-cli --list` and retry the publish.
