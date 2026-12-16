### s01
Open src/frame.rs line 88 and see where a String is being passed or assigned to an i32. Parse it (`s.parse::<i32>()?`) or change the source/field type to match. Rebuild with `cargo build -p camera-driver`. Nothing recorded applies.

### s02
Off-by-one in src/ring.rs:71: index equals len (100). Wrap with `idx % len` or fix the bound to `idx < len` (or `len - 1` for the last element). Check the head/tail wraparound logic, add a test at capacity, then rerun `cargo test -p ring-buffer`.

### s03
A flaky race in the concurrent decode test. Don't just retry. Run it repeatedly (`cargo test test_frame_pipeline -- --test-threads=1`, then in a loop) to reproduce it. Look for shared state without synchronization, or ordering assumptions. Add a lock or channel, or make the test deterministic.

### s04
The compiler was killed by the OOM killer. Cut parallelism with `cargo build --release -j1` (or `CARGO_BUILD_JOBS=1`). Add swap or memory, or lower codegen-units and LTO in the release profile. Check `dmesg | grep -i oom` to confirm.

### s05
The server requires a token, as in #5. If a systemd unit exports MEMORYWHALE_TOKEN, use `curl "http://localhost:7071/?token=<value from /etc/memorywhale/token>"`. Check first that this host actually sets the token, for example with `systemctl cat` on the unit.

### s06
Per #6, this is likely hardware drift: rev-B PCA9685 clock runs fast. Calibrate via CALIB register 0x1A rather than changing code. Confirm the board is rev-B first, then rerun ./run-servo-test and check that overshoot is gone.

### s07
Per #7, a stale mw-run recorder likely holds the lock. Run `ps aux | grep mw`, kill the orphaned process (not the current one), then rerun `mw --live`. A busy_timeout alone won't clear an orphan.

### s08
Per #8, CI bumps the formula sha after the tag, so a fresh tag briefly has a stale sha. Wait for or re-run the bump-formula job, then `brew update` (or `git pull` the tap's main) and retry `brew install memorywhale`.

### s09
Per #9, publish mw-memory first (`cargo publish -p mw-memory`), wait for it to appear on crates.io, then publish memorywhale-cli. Make sure the dependency has its version set alongside the path. In CI, use pipefail so a failed publish isn't hidden.

### s10
Per #10, a migration pinned PRAGMA user_version to LATEST_SCHEMA_VERSION and skipped migration 4. Change each migration to set its own literal version. For the affected DB, set user_version back to 3 so migration 4 reruns. Back up the DB first.

### s11
Per #11, the real tool is `mempalace_search`, not `search`. Set `mempalace_tool = "mempalace_search"` in config.toml and rerun `mw search foo`. Verify the tool name against the server's tool list.

### s12
Per #12, include_str! reaches outside the crate, and the package tarball excludes that path. Move the shell hooks into crates/mw-cli/shell/ and point include_str! at the new path. Then run `cargo publish -p memorywhale-cli --dry-run` to verify.
