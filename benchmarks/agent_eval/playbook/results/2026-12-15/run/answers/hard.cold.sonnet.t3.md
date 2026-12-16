### s01
Open src/frame.rs line 88 and see which value is a String where an i32 is expected. Parse it (`s.parse::<i32>()?`) or fix the upstream type/field so the types match. Rebuild with `cargo build -p camera-driver`. Check other call sites of that field for the same mismatch.

### s02
Off-by-one: index equals len (100). Fix src/ring.rs:71 to wrap with `idx % self.buf.len()` (or `>=` check) instead of indexing at capacity. Verify the head/tail wrap logic and the full condition. Add a regression test that fills exactly 100 elements, then run `cargo test -p ring-buffer`.

### s03
Flaky test, a likely race in concurrent_decode. Don't just accept the retry. Run it in a loop (`for i in $(seq 50); do cargo test test_frame_pipeline -- --test-threads=1`) to reproduce. Look for shared state, ordering assumptions, or timing sleeps. Fix with proper synchronization (join, channels, barrier), not delays.

### s04
The compiler was OOM-killed. Lower memory use: `cargo build --release -j 1`, or set `CARGO_BUILD_JOBS=1`. Consider `codegen-units` higher, `lto=off` or thin, and add swap or more RAM. Check with `free -h` or `dmesg | grep -i oom`. Rebuild afterwards.

### s05
The server at 7071 requires auth. This is likely the mw-serve dashboard with a token. Find the token (startup output or config, e.g. an env var or token file) and send `curl -H "Authorization: Bearer $TOKEN" http://localhost:7071/`. Don't disable auth. Check docs/reference/cli.md for the exact header or query form.

### s06
A consistent ~4% overshoot is a systematic error, such as a gain or scale or calibration constant. Check the PID gains (reduce Kp or add derivative damping), the units and conversion factor (deg vs. counts), and the feedforward. Compare the measured/commanded ratio (about 1.04) with a constant in config, then fix and re-run the test.

### s07
The SQLite database is locked by another process or a stale lock. Find other mw/mw-serve/mw-mcp processes holding it (`ps`, `lsof` on memorywhale.sqlite3) and stop them if they are mine. Retry. If it persists, enable WAL mode and a busy_timeout in the connection code. Don't delete the database.

### s08
A checksum mismatch means the formula's sha256 is stale or the artifact changed. Don't bypass it. Re-download the release tarball, compute `shasum -a 256`, and compare with the published checksum. If the release was legitimately re-cut, update the formula/tap sha256 and push. Otherwise treat it as tampered and investigate.

### s09
mw-memory ^0.2 isn't on crates.io. Publish dependencies first: `cargo publish -p mw-memory` (and any other path crates), in dependency order, wait for the index to update, and make sure its version is 0.2.x. Give path deps both `path` and `version` in Cargo.toml. Then publish memorywhale-cli.

### s10
The database schema is older than the code: migration for error_fingerprint hasn't run. Run the migration/init that adds the column (open with the current mw, or `ALTER TABLE ... ADD COLUMN error_fingerprint TEXT`). Back up the sqlite file first. Check the migrations code runs on open. Then retry the search.

### s11
This is a warning with a fallback: mw still works using the local engine. The mempalace-mcp server doesn't expose a `search` tool, likely a version mismatch. Update or reinstall mempalace-mcp, or check its tool list. Otherwise accept local results or unset the engine. Not a blocker.

### s12
The crate references a file outside its package directory (../../../../linux/shell/memorywhale.sh), which isn't included in the published tarball. Copy the script into the crate (e.g. crates/mw-cli/shell/), point include_str! at it, and add it to Cargo.toml `include` if needed. Verify with `cargo package -p memorywhale-cli`.
