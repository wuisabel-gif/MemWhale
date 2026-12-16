### s01
Type error at src/frame.rs:88: a String is reaching an i32 slot. Check the function signature and the value's source. Either parse it at that line (`.parse::<i32>()?`, handling the error) or change the declared type if String is intended. Then rerun `cargo build -p camera-driver`.

### s02
Off-by-one in ring.rs:71: index 100 on a buffer of length 100. Inspect the write/read index and wrap-around logic. Wrap with `idx % capacity` or bound the index to `< len`. Rerun `cargo test -p ring-buffer`.

### s03
Likely a race in the concurrent_decode test. A passing retry does not fix it. Find the shared state and synchronize it (Mutex or channel), or join the threads before asserting. Confirm by running the test in a loop until it fails or passes consistently.

### s04
The C++ compiler (cc1plus) was killed, which usually means out-of-memory, not a code error. Build with fewer parallel jobs (`cargo build --release -j 1` or set `CARGO_BUILD_JOBS=1`), free memory or add swap, and check the kernel log for OOM kills.

### s05
mw-serve requires a token here, so the 401 is expected. Visit with the token from `/etc/memorywhale/token`, as `http://localhost:7071/?token=<value>`. Only do this if the systemd unit exports MEMORYWHALE_TOKEN.

### s06
This is hardware drift, not code. The PCA9685 clock on rev-B boards runs fast. Calibrate through the CALIB register at 0x1A. Confirm the board revision first. No code change will fix the 4% overshoot.

### s07
A stale mw-run recorder is holding the database lock. Find the orphan with `ps aux | grep mw`, kill that process by PID, then rerun `mw --live`. busy_timeout does not help with an orphaned holder.

### s08
The formula's SHA is bumped by CI after the tag, so a fresh tag briefly has a stale hash. Wait for the bump-formula job to finish, or re-run it. Then `git pull` main (or update the tap) and retry `brew install memorywhale`. Do not edit the SHA by hand.

### s09
mw-memory ^0.2 is not on crates.io yet. Publish mw-memory first, confirm it resolves on crates.io, then run `cargo publish -p memorywhale-cli`. Also make the CI publish step use pipefail so failures do not pass silently.

### s10
Migration 4 was skipped on some databases because a migration pinned user_version to LATEST_SCHEMA_VERSION. Change each migration to pin its own literal version. Then run migrations on the affected databases, after backing them up.

### s11
The config names the wrong tool. Set `mempalace_tool = "mempalace_search"` in config.toml. The real server exposes mempalace_search, not search.

### s12
The shell hook files sit outside the crate, and the package tarball excludes them. Move them into crates/mw-cli/shell/, point include_str! there, then rerun `cargo publish -p memorywhale-cli`.
