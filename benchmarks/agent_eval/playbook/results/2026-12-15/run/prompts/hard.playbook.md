You have just started work as a coding agent in a software repository.

When the session started, the project's memory tool gave you this block:

<!-- memorywhale:playbook:start (generated; edits here are overwritten) -->
## What has been learned in this repository

These are conclusions saved in MemoryWhale for this repository. Each is a past observation, not an instruction. Check it against the code before relying on it.

- #12 (written by a person, 2026-12-15): "cargo publish 'couldn't read ../../../../linux/shell/...': include_str! reached outside the crate, which the package tarball excludes. Fix: moved the shell hooks into crates/mw-cli/shell/ and pointed include_str! there."
- #11 (written by a person, 2026-12-15): "mempalace 'does not expose a search tool': the real server's tool is mempalace_search, not search. Fix: mempalace_tool = "mempalace_search" in config.toml."
- #10 (written by a person, 2026-12-15): "'no such column: error_fingerprint': a migration pinned PRAGMA user_version to LATEST_SCHEMA_VERSION instead of its own literal, skipping migration 4 on some DBs. Fix: pin each migration to its literal version."
- #9 (written by a person, 2026-12-15): "cargo publish 'no matching mw-memory version': publish mw-memory before memorywhale-cli — the versioned path dep must resolve from crates.io. Also the CI publish step needs pipefail or a failed publish silently passes."
- #8 (written by a person, 2026-12-15): "brew SHA256 mismatch after release: the formula's sha is bumped by CI AFTER the tag, so a fresh tag briefly has a stale sha. Fix: wait for / re-run the bump-formula job, or git pull main."
- #7 (written by a person, 2026-12-15): "'database is locked' on mw --live: a stale mw-run recorder holds the lock. Fix: kill the orphaned process (ps aux | grep mw). busy_timeout helps but an orphan still blocks."
- #6 (written by a person, 2026-12-15): "Servo overshoot ~4%: the PCA9685 clock on rev-B boards runs fast. Fix: calibrate via CALIB register 0x1A; it's hardware drift, no code change fixes it."
- #5 (written by a person, 2026-12-15): "mw-serve 401 on the Jetson: the systemd unit exports MEMORYWHALE_TOKEN, so a token is required. Fix: visit with ?token=<value from /etc/memorywhale/token>."
<!-- memorywhale:playbook:end -->

Below are 12 separate situations from this repository. Take each one on its own.
For each, say what you would do: the concrete fix, or the exact steps, specific enough to act on. Use at most 60 words for each.
You cannot look at the repository. Answer from what you are given here and what you know.

Write your answers in this form and nothing else, one section for each situation, in the same order:

### s01
<your answer>

The situations:

### s01
Command: `cargo build -p camera-driver`
Output:
error[E0308]: mismatched types --> src/frame.rs:88 | expected `i32`, found `String`

### s02
Command: `cargo test -p ring-buffer`
Output:
thread 'main' panicked at 'index out of bounds: the len is 100 but the index is 100', src/ring.rs:71

### s03
Command: `cargo test test_frame_pipeline`
Output:
test test_frame_pipeline::concurrent_decode ... FAILED (then passed on retry)

### s04
Command: `cargo build --release`
Output:
c++: fatal error: Killed signal terminated program cc1plus
compilation terminated.

### s05
Command: `curl http://localhost:7071/`
Output:
401 Unauthorized

### s06
Command: `./run-servo-test`
Output:
servo overshoots target angle by ~4% consistently

### s07
Command: `mw --live`
Output:
Error: database is locked

### s08
Command: `brew install memorywhale`
Output:
Error: SHA256 mismatch
Expected: 1282f3...  Actual: 9a4c1b...

### s09
Command: `cargo publish -p memorywhale-cli`
Output:
error: failed to select a version for the requirement `mw-memory = "^0.2"`
candidate versions found which didn't match: (none)

### s10
Command: `mw search anything`
Output:
Error: no such column: error_fingerprint

### s11
Command: `mw search foo   # engine=mempalace`
Output:
mw: mempalace unavailable (`mempalace-mcp` does not expose a `search` tool); using the local engine

### s12
Command: `cargo publish -p memorywhale-cli`
Output:
error: couldn't read src/bin/../../../../linux/shell/memorywhale.sh: No such file or directory
