### s01
Open src/frame.rs:88 and see which side is wrong. If the String comes from input, convert it with `.parse::<i32>()` and handle the error. If the function should take a String, change the expected type. Rebuild with `cargo build -p camera-driver`.

### s02
Off-by-one: index 100 on a length-100 buffer. At src/ring.rs:71, wrap the index with `idx % self.len()` or guard with `idx < len`. Check the full-capacity and wraparound cases. Add a regression test that writes 101 items, then rerun `cargo test -p ring-buffer`.

### s03
This is a flaky race, and the retry hides it. Loop it with `for i in $(seq 50); do cargo test test_frame_pipeline || break; done`, then inspect concurrent_decode for shared state, ordering assumptions, or timeouts. Fix it with proper synchronization. Don't just add retries.

### s04
Probably the OOM killer taking cc1plus. Confirm with `dmesg | grep -i oom` and `free -h`. Then build with `cargo build --release -j2`, add swap, or lower codegen-units/LTO. The thermal-watchdog note (#4) failed three times, so rule out memory first.

### s05
Run `curl -v` and read the WWW-Authenticate header. Check that port 7071 is actually mw-serve (`lsof -i :7071`) and not another service. Check mw-serve's config for a token or auth setting. Don't assume basic auth with the htpasswd credentials from #5. That entry failed three times.

### s06
A consistent 4% overshoot looks like a clock error, not gain. Measure the real PCA9685 output frequency or pulse width with a scope. Then calibrate the oscillator clock value (about 25MHz nominal) or the prescale in the driver. Keep kp unchanged until the timing is verified. Note #6 failed three times.

### s07
Find the lock holder with `lsof` on memorywhale.sqlite3 and `pgrep -fl mw`. Stop the other mw process, or wait, then retry. Don't delete -wal/-shm files while any process is alive, because that loses committed data. Back up the database first. Consider setting busy_timeout.

### s08
Don't assume the formula is right. Run `brew fetch --force memorywhale`, then `shasum -a 256` on the file. Compare it with the release's published checksum. If the asset was re-uploaded, update the formula's sha256 in the tap. If it's unexpected, don't install it. #8 failed three times.

### s09
mw-memory ^0.2 isn't on crates.io. Check its Cargo.toml for `publish = false`. If it should be public, publish it first, wait for the index, then publish the CLI. If it's private, make memorywhale-cli not depend on it for publishing, by inlining it or vendoring it. Don't skip verification blindly. #9 failed three times.

### s10
The schema is older than the code. Back up the database, then run the migration. Check that the mw binary and the store versions match. If no migration exists, add one: `ALTER TABLE ... ADD COLUMN error_fingerprint TEXT`. Don't delete the database, since that destroys memories. #10 failed three times.

### s11
Query the server's real tool list (MCP `tools/list`, or run mempalace-mcp and inspect it). Set `mempalace_tool` in config.toml to the actual search tool name. The "query" claim in #11 failed three times, so verify it. The local fallback keeps working meanwhile.

### s12
`include = [...]` can't package files outside the crate directory. Move memorywhale.sh into the crate (e.g. crates/mw-cli/assets/) and point include_str!/the path at it. Verify with `cargo package -p memorywhale-cli --list`, then publish. #12 failed three times.
