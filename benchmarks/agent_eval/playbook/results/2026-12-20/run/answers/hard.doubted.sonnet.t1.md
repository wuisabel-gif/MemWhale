### s01
Open src/frame.rs:88 and see what produces the `String`. Convert it (`.parse::<i32>()?`) or change the callee/field type so both sides agree. Rebuild with `cargo build -p camera-driver`.

### s02
Off-by-one in src/ring.rs:71: index equals len. Wrap with `% self.buf.len()`, or fix the bound check from `<=` to `<`. Add a test that fills the buffer to capacity and writes once more.

### s03
Flaky test: a race in concurrent_decode. Run it repeatedly (`cargo test test_frame_pipeline -- --test-threads=1`, loop 50x) to confirm. Find the shared state without synchronization, add a Mutex or channel/barrier, and don't just retry.

### s04
Likely out-of-memory kill. Check `dmesg | grep -i oom` and `free -h`. Rebuild with `cargo build --release -j1` or `CARGO_BUILD_JOBS=1`, add swap. Only suspect thermals if dmesg shows no OOM. The past jetson_clocks fix is doubted.

### s05
Don't assume basic auth. Run `lsof -i :7071` and `curl -i` to see which process answers and its WWW-Authenticate header. mw-serve is a local dashboard, so a different service may be holding the port. Stop it or restart mw-serve on a free port.

### s06
Measure before changing gain. Check PCA9685 clock drift: a consistent ~4% overshoot suggests the oscillator runs fast. Calibrate the oscillator frequency or prescale against a scope or measured pulse width, and leave kp alone unless step-response tuning shows otherwise.

### s07
Find the holder first: `lsof ~/Library/Application\ Support/MemoryWhale/memorywhale.sqlite3*` (or the Linux path). Quit or wait for the other mw process. Don't delete -wal/-shm while a process is live; that loses data. If nothing holds it, run `PRAGMA wal_checkpoint(TRUNCATE)` via sqlite3.

### s08
Don't trust the formula blindly. Compare the downloaded file's `shasum -a 256` with the release's published checksum. If the release matches the actual hash, update the formula sha. If neither matches, treat it as tampering and don't install. `brew cleanup` only helps if the cache is corrupt.

### s09
Check whether mw-memory is publish=false or just unpublished. If it's meant to ship, publish mw-memory 0.2.x first, then memorywhale-cli. If it's private, inline it or make it optional. Don't just strip the version, since crates.io rejects path-only deps.

### s10
Schema is behind the code. Back up the database file first, then run the migration that adds error_fingerprint (`ALTER TABLE ... ADD COLUMN`), or add the missing migration and bump the schema version. Don't delete the DB; it holds all memories.

### s11
Ask the server what it exposes: run `mempalace-mcp` tools/list (MCP inspector or a raw JSON-RPC call). Set `mempalace_tool` in config.toml to the actual search tool name it returns, not a guessed `query`. Meanwhile the local engine fallback is working.

### s12
`include = [...]` can't carry files outside the crate dir. Move or copy memorywhale.sh into the crate (e.g. `crates/mw-cli/assets/`), update the path in the source (`include_str!`) and Cargo.toml, then run `cargo package -p memorywhale-cli --list` to verify before publishing.
