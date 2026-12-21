### s01
Fix the type mismatch at src/frame.rs:88. Read the String value and convert it explicitly with `.parse::<i32>()`, handling the error with `?` or a match. If the field is meant to hold text, change its declared type instead. Then rerun `cargo build -p camera-driver`.

### s02
This is an off-by-one panic at src/ring.rs:71: index 100 on a length-100 buffer. Wrap the index with `(head + i) % capacity`, or check `index < len` before indexing. Make loops stop at len-1. Rerun `cargo test -p ring-buffer`.

### s03
This is a race in concurrent_decode, not a fix-on-retry case. Reproduce by looping the test, e.g. `for i in $(seq 50); do cargo test test_frame_pipeline; done`. Remove the shared-state race with a barrier or by joining threads before asserting. Do not treat the retry pass as a fix.

### s04
"Killed" with cc1plus means the kernel OOM killer stopped the compiler. Check `dmesg` to confirm. Reduce parallel jobs with `cargo build --release -j 1` or `CARGO_BUILD_JOBS=1`, or add swap or free RAM, then rebuild.

### s05
mw-serve requires a token, so the 401 is expected. Find the value in MEMORYWHALE_TOKEN or /etc/memorywhale/token on the host. Open `http://127.0.0.1:7071/?token=<value>`. Do not paste the token into shared logs or commits.

### s06
This is hardware drift, not a code bug. Confirm the board is rev-B, where the PCA9685 clock runs fast. Calibrate the clock through the CALIB register at 0x1A. No software change to the servo logic will fix it.

### s07
A stale mw-run recorder is holding the database lock. Run `ps aux | grep mw` and kill the orphaned mw-run process by PID. Then rerun `mw --live`. busy_timeout alone will not clear an orphan.

### s08
The CI bump-formula job sets the sha after the tag, so a fresh tag briefly has a stale sha. Wait for the bump-formula job to finish, or re-run it. Then `git pull` main and retry `brew install memorywhale`. Do not edit the sha by hand.

### s09
mw-memory is not on crates.io yet, so the versioned path dependency cannot resolve. Run `cargo publish -p mw-memory` first. Wait for the index to update, then publish memorywhale-cli. Add `set -o pipefail` to the CI publish step.

### s10
A migration pinned user_version to LATEST_SCHEMA_VERSION, so migration 4 was skipped. Change each migration to set its own literal version. Back up the affected database, then run migrations so migration 4 applies. Rerun `mw search anything`.

### s11
The configured tool name is wrong. The real mempalace-mcp tool is `mempalace_search`. Set `mempalace_tool = "mempalace_search"` in config.toml. Rerun `mw search foo` and confirm it uses the mempalace engine.

### s12
include_str! reaches outside the crate, and the package tarball excludes that path. Move the shell hooks into crates/mw-cli/shell/. Point include_str! at that location. Rerun `cargo publish -p memorywhale-cli`.
