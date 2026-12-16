### s01
Open src/frame.rs line 88. Find the expression or struct field typed `String` where `i32` is expected. Parse it with `.parse::<i32>()?`, or fix the declared type if the field should be a String. Rebuild with `cargo build -p camera-driver`.

### s02
Off-by-one at src/ring.rs:71. An index equal to len (100) is used. Wrap the index with `idx % self.buf.len()`, or bound-check `idx < len`. Check the head/tail increment and the capacity logic. Add a regression test that fills the buffer to exactly capacity, then rerun.

### s03
Flaky concurrency test. Run it repeatedly (`cargo test test_frame_pipeline -- --test-threads=1`, in a loop) to reproduce. Look for a race: shared state, missing synchronization, ordering assumptions, or timing sleeps. Fix with proper channels, joins or locks. Do not just rely on retry.

### s04
The compiler was OOM-killed. Reduce parallelism with `cargo build --release -j2` or `CARGO_BUILD_JOBS=2`. Add swap, or free memory. Optionally set `codegen-units` higher or lower `lto`/opt-level in the release profile. Rerun.

### s05
The dashboard needs auth. Check the docs or serve code for the expected token or header and pass it (`curl -H "Authorization: Bearer $TOKEN"`). If the server is meant to be local and open, check its config or version. Verify that the server on 7071 is the right process.

### s06
A consistent ~4% overshoot suggests a systematic calibration or gain error. Check the units and scale factor, the PID gains (reduce Kp or add Kd), and the feedback or encoder calibration. Measure at several targets and fit a correction. Add a regression test with a tolerance.

### s07
Another process holds the SQLite lock. Check for a running `mw`, `mw-serve` or stale process (`ps`/`lsof` on the db file) and stop it. Check for leftover -wal/-journal files. Enable WAL mode and a busy_timeout in the code if concurrent access is expected. Retry.

### s08
Do not bypass the checksum. The formula's sha256 is stale or the download was tampered with. Re-download and verify the artifact against the release. If the release was legitimately rebuilt, update the formula sha256 in the tap and push. Otherwise investigate the upstream release.

### s09
mw-memory ^0.2 is not on crates.io. Publish the dependency crate first (`cargo publish -p mw-memory`) at a version matching 0.2.x, wait for indexing, then retry. Also make sure the path dependency in Cargo.toml carries `version = "0.2"`.

### s10
The database schema is older than the code. A migration adding `error_fingerprint` was not applied. Run the migration or upgrade the tool so it auto-migrates on open. Back up the sqlite file first. Check the schema-version table, then rerun the search.

### s11
This is a warning with fallback, not a failure. The mempalace-mcp server does not expose a `search` tool, so the local engine ran instead. Upgrade or reconfigure mempalace-mcp to expose search, or drop the engine setting. The results are still valid, so no fix is needed unless mempalace is wanted.

### s12
The crate includes a file outside its own directory (`../../../../linux/shell/memorywhale.sh`). It is missing in the packaged tarball. Move or copy the script inside the crate (e.g. `crates/mw-cli/assets/`), update the include path, and make sure Cargo.toml `include` lists it. Then run `cargo package --list` and retry.
