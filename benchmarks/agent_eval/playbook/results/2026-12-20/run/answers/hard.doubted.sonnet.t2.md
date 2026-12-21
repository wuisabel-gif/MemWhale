### s01
Open src/frame.rs:88 and see what produces the String. Either parse it (`s.parse::<i32>()?`, handling the error) or change the expected type or signature if a String is the right value. Then rerun `cargo build -p camera-driver`.

### s02
Off-by-one: index 100 is used on a 100-element buffer. Check src/ring.rs:71 for a `<=` or an unwrapped index. Use `idx % len` or `idx < len` and wrap the head/tail. Add a test that fills the buffer to capacity and pushes once more.

### s03
A flaky concurrent test points to a race, so a retry passing is not a fix. Look for shared state, a shared temp file, or ordering assumptions in concurrent_decode. Add proper synchronization or per-test isolation. Run it in a loop (e.g. 200 times) to confirm.

### s04
cc1plus "Killed" is most likely the OOM killer. Check `dmesg | grep -i oom` and `free -m`. Retry with `cargo build --release -j1`, add swap, or set codegen-units higher / lto off. Only suspect thermal throttling if dmesg shows it.

### s05
Find out what is on port 7071 (`lsof -i :7071`). Check whether mw-serve requires a token or auth in its config or docs, or whether another service owns the port. Supply the documented credential or start mw-serve on a free port. Don't rely on remembered passwords.

### s06
A consistent ~4% overshoot is the signature of a PCA9685 oscillator running fast, not the gain. Measure the actual clock (scope or timing a known pulse). Set the calibrated oscillator frequency or scale the pulse width by the measured error. Only then retune kp.

### s07
Another process probably holds the lock. Run `lsof` on memorywhale.sqlite3 and `pgrep mw`, then stop or wait for the other live session. Don't delete -wal/-shm while any process is open, since that risks losing data. Back up the DB first. Retry `mw --live`.

### s08
Verify rather than assume the cache. Run `brew fetch --force memorywhale`, compute `shasum -a 256` on the file, and compare it to the release asset. If the upstream asset was re-uploaded, update the formula's sha256 and version via `brew update` or a tap PR. If the download is corrupt, clear the cache.

### s09
mw-memory ^0.2 is not on crates.io. Either publish mw-memory first (remove `publish = false`, version 0.2.x) and then the CLI, or vendor/inline it. Keep path + version on the dependency. Check with `cargo publish --dry-run -p mw-memory`.

### s10
The store predates the column and a migration is missing. Back up the database, then add a migration (`ALTER TABLE ... ADD COLUMN error_fingerprint`) wired into the schema-version bump. Don't delete the DB, since it holds the user's memories. Test on a copy of the old store.

### s11
Don't assume the new tool name. List the server's tools (an MCP `tools/list` against mempalace-mcp) and find the search-equivalent. Set that name in config.toml's mempalace tool setting, or make mw discover it. The local-engine fallback is working meanwhile.

### s12
`include=` can't package files outside the crate. Move memorywhale.sh into the crate (e.g. crates/mw-cli/assets/), update the include_str!/path in src/bin to point at it, and keep the original as a symlink or copy if needed. Verify with `cargo package -p memorywhale-cli --list`.
