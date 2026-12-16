### s01
Open src/frame.rs line 88 and fix the type mismatch: the expression yields a String where i32 is expected. Parse it (`s.parse::<i32>()?`) or change the source/field type so they agree. Rebuild with `cargo build -p camera-driver`. The playbook has nothing relevant.

### s02
Off-by-one at src/ring.rs:71: index 100 on a length-100 buffer. Valid indices are 0..99. Wrap with `idx % self.len()` or fix the bound check (`<` not `<=`). Add a test that writes exactly capacity+1 items, then rerun `cargo test -p ring-buffer`.

### s03
Flaky test: it passed on retry, so there is a race in concurrent_decode. Run it repeatedly (`cargo test test_frame_pipeline -- --test-threads=1`, then in a loop) to reproduce. Look for shared state, missing synchronization, or timing assumptions in the decoder. Fix the race rather than adding retries.

### s04
The compiler was killed by the OOM killer (cc1plus). Reduce memory use: `cargo build --release -j1` or `-j2`, add swap, or close other processes. Optionally set `CARGO_PROFILE_RELEASE_LTO=off` or raise `codegen-units`. Check `dmesg | grep -i oom` to confirm.

### s05
A 401 means a token is required. Per #5, the systemd unit exports MEMORYWHALE_TOKEN. Visit `http://localhost:7071/?token=<value from /etc/memorywhale/token>`, or `curl "http://localhost:7071/?token=$(cat /etc/memorywhale/token)"`. Confirm that is the cause first.

### s06
This matches #6: the PCA9685 clock on rev-B boards runs fast, which is hardware drift. First confirm the board is rev-B. Then calibrate through CALIB register 0x1A. Changing the code won't fix it.

### s07
Per #7, a stale mw-run recorder is probably holding the lock. Find it with `ps aux | grep mw`, confirm it is orphaned, kill it, and rerun `mw --live`. A busy_timeout does not help against an orphan.

### s08
Per #8, CI bumps the formula sha after the tag, so a fresh tag briefly has a stale sha. Wait for or re-run the bump-formula job. Then run `brew update` (or git pull on the tap/main) and retry `brew install memorywhale`.

### s09
Per #9, publish mw-memory first (`cargo publish -p mw-memory`), wait for it to appear on crates.io, then publish memorywhale-cli. The versioned path dependency must resolve from the registry. In CI, add pipefail so a failed publish does not pass silently.

### s10
Per #10, a migration set PRAGMA user_version to LATEST_SCHEMA_VERSION, so migration 4 was skipped. Fix the migrations so each pins its own literal version. For the affected DB, set user_version back to 3 so migration 4 reruns. Back up the DB first.

### s11
Per #11, the real server's tool is mempalace_search, not search. Set `mempalace_tool = "mempalace_search"` in config.toml, then rerun `mw search foo`. The fallback to the local engine is harmless meanwhile.

### s12
Per #12, include_str! reached outside the crate, so the tarball excludes the file. Move the shell hooks into crates/mw-cli/shell/ and point include_str! at that path. Then verify with `cargo package -p memorywhale-cli` before publishing.
