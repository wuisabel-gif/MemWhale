### s01
Open src/frame.rs line 88 and see where the String comes from. Either parse it (`s.parse::<i32>()?`, handling the error) or change the receiving type or signature to String. Then rebuild with `cargo build -p camera-driver`.

### s02
Off-by-one at src/ring.rs:71. Valid indices are 0..len-1, so index 100 on a len of 100 is out of range. Wrap the index with `% self.buf.len()` or fix the `<=` to `<`. Add a test at the boundary and rerun `cargo test -p ring-buffer`.

### s03
Don't just add `#[retry(3)]`, because that hides a real race. Run the test in a loop, find the shared state or timing assumption in concurrent_decode (ordering, sleep, unsynchronized buffer), and synchronize it with a channel or barrier. Use retry only as a labelled temporary stopgap.

### s04
Don't assume the cause. Check `dmesg | tail` for the OOM killer or thermal throttling. If it is OOM, build with `cargo build --release -j1` and add swap. If it is thermal, run `sudo jetson_clocks --fan` first. Rebuild and confirm.

### s05
Verify first: check whether the service on port 7071 has basic auth enabled (config or proxy). If so, send credentials with `curl -u mw:<password> http://localhost:7071/`. The htpasswd file holds hashes, not the password, so get the real password from the owner. Don't disable auth.

### s06
Plausible cause is the proportional gain. Open servo.toml and check `kp`. Lower it a little (1.20 to 1.15), rerun ./run-servo-test and confirm the overshoot is gone with no oscillation. If it persists, check the PWM clock and calibration.

### s07
Another process may hold the lock. Check with `ps` and close any other mw instance first. If none is running, back up the database, then run `sqlite3 memorywhale.sqlite3 "PRAGMA wal_checkpoint(TRUNCATE)"`. Only delete the -wal and -shm files as a last resort, since unflushed writes are lost.

### s08
Stale cache is the likely cause. Run `brew cleanup -s memorywhale` and reinstall. If the mismatch remains, don't trust the formula blindly: download the release tarball, compute `shasum -a 256`, compare with the published checksum, and update the formula's sha only if the file is legitimate.

### s09
mw-memory isn't on crates.io, and crates.io rejects unpublished dependencies, so removing the version or using --no-verify won't work. Either publish mw-memory first (and drop any `publish = false`), or fold its code into the CLI crate. Then depend on the matching version and publish.

### s10
The schema is older than the code. Don't delete the database, because that loses saved memory. Back it up, then add a migration: `ALTER TABLE ... ADD COLUMN error_fingerprint TEXT`, bump the schema version, and run it at open time. Rerun `mw search anything`.

### s11
The mempalace server renamed its tool. List the server's tools to confirm the name is `query`, then set `mempalace_tool = "query"` in config.toml. Rerun `mw search foo` and check that it no longer falls back to the local engine.

### s12
`include` can't reach outside the crate directory, so cargo won't package ../../../../linux/shell/memorywhale.sh. Copy the script into the crate (e.g. crates/mw-cli/assets/), point the code's include_str! or path at it, and keep it in sync. Then run `cargo package -p memorywhale-cli --list` and publish.
