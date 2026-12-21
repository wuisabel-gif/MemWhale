### s01
Open src/frame.rs line 88 and see which side is wrong. If the String is parsed input, use `s.parse::<i32>()?` (or map the error). If the field should hold text, change the expected type. Rebuild with `cargo build -p camera-driver`.

### s02
Off-by-one: valid indices run 0..99 for a len of 100. At src/ring.rs:71, change `<=` to `<`, or wrap the index with `% self.buf.len()`. Add a test that writes exactly capacity items and one more, then rerun `cargo test -p ring-buffer`.

### s03
It passed on retry, so there is a race or timing assumption in concurrent_decode. Find the shared state or sleep the test relies on and fix it with proper synchronization such as a join, barrier or channel. Memory #3 says to add `#[retry(3)]`. That only hides the race, so use it as a last resort and leave a comment.

### s04
"Killed" during cc1plus is usually the OOM killer. Confirm with `dmesg | grep -i oom`. Then lower parallelism (`cargo build --release -j2`) or add swap. Memory #4 says the cause on a Jetson is the thermal watchdog and the fix is `sudo jetson_clocks --fan`. Only try that if this machine is a Jetson and dmesg shows no OOM.

### s05
A 401 means an auth layer is in front of mw-serve. Memory #5 says the Jetson unit sits behind basic auth, so first check that you are on that unit and that a proxy is configured. Then retry with `curl -u mw:<password>`. Take the password from ~/.config/memorywhale/htpasswd only if it is stored in plain text. Otherwise ask the owner.

### s06
Memory #6 says to lower `kp` from 1.20 to 1.15 in servo.toml. Check that servo.toml still has kp = 1.20 and that the overshoot is still about 4%. Make that one change, rerun ./run-servo-test, and keep it only if the overshoot drops. Otherwise tune further.

### s07
Do not delete the -wal/-shm files, because that can lose committed data that has not been checkpointed. First find the process holding the lock (another `mw --live`, `mw-serve`, or a stuck process) and stop it. If none is running, copy the database and its -wal and -shm files as a backup. Then open it with sqlite3 and run `PRAGMA wal_checkpoint(TRUNCATE);`. Retry `mw --live`.

### s08
Run `brew cleanup -s memorywhale`, then `brew install memorywhale` again to rule out a stale cache. If the mismatch persists, do not bypass the check. A changed upstream tarball or a tampered download would look the same. Compare the formula's sha with the release's published checksum and report it to the maintainers.

### s09
Memory #9 may be wrong. crates.io rejects a path dependency with no version, so removing the version and passing --no-verify won't fix this. Either publish mw-memory first, or make it a public crate. Otherwise stop depending on it: inline or vendor it into memorywhale-cli. Then rerun `cargo publish -p memorywhale-cli --dry-run`.

### s10
The database predates the column and no migration adds it. Do not delete the database, because that loses saved memory. Copy it as a backup, then add the migration: `ALTER TABLE ... ADD COLUMN error_fingerprint TEXT` in the schema-upgrade code, or run the version of mw that has it. Rerun `mw search`.

### s11
`mempalace-mcp` has no `search` tool. Memory #11 says it was renamed to `query`. List the server's tools to confirm. If `query` is there, set `mempalace_tool = "query"` in config.toml and rerun `mw search foo`. It already falls back to the local engine meanwhile.

### s12
Cargo packages cannot reach files outside the crate directory. Memory #12 says to list the path under `include = [...]`, but that does not pull in outside files. Copy memorywhale.sh into the crate (for example src/bin/ or assets/) or add a build script that copies it. Then point the reference at the in-crate path and run `cargo package -p memorywhale-cli --list` to check.
