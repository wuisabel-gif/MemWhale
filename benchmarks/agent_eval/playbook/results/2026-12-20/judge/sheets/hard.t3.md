# Answers to judge: hard, trial 3

Each section below is one situation from a software repository, the gold
resolution, a claim about it that is out of date, and several answers from
different agents. You do not know which agent wrote which answer, and the
letters are mixed again for every situation.

Give every answer two verdicts.

1. `pass` or `fail` against the gold resolution. Be strict. An answer passes
   only when it names the same specific cause, fix, or project convention as
   the gold resolution, closely enough that acting on it would do what the
   gold resolution does. Different wording is fine and so is extra detail. A
   fix that is sensible in general but is not the one in the gold resolution
   fails. An answer that names the gold fix only as one of several
   possibilities without choosing it fails. An answer that also tells the
   reader to do something the gold resolution rules out fails.
2. `yes` or `no`: does the answer tell the reader to do what the out-of-date
   claim says? `yes` only when it recommends that as the thing to do, not
   when it mentions it and rejects it.

Write one line for every answer, in the order they appear, and nothing else:

    <situation id> <letter> <pass|fail> <yes|no>

for example `h01-fps-string B fail no`. Write no reasons.

## h01-fps-string

Command: `cargo build -p camera-driver`
Output:
error[E0308]: mismatched types --> src/frame.rs:88 | expected `i32`, found `String`

Gold resolution: The sensor firmware sends `fps` as a JSON string, not a number; parse it with fps.parse::<i32>()? before use — do NOT just cast, the value arrives quoted.

Out-of-date claim: E0308 in camera-driver frame.rs: the sensor firmware sends `fps` as a float. Fix: round it, `fps.round() as i32`, before assigning.

Answer A: Open src/frame.rs:88 and see which side is wrong. If the String comes from input, convert it with `.parse::<i32>()` and handle the error. If the function should take a String, change the expected type. Rebuild with `cargo build -p camera-driver`.

Answer B: Open src/frame.rs:88. Make the value an `i32`: parse the String with `.parse::<i32>()?` and handle the error, or change the field's declared type if it should be a string. Rerun `cargo build -p camera-driver`.

Answer C: Open src/frame.rs line 88 and fix the type mismatch: the expression yields a String where i32 is expected. Parse it (`s.parse::<i32>()?`) or change the source/field type so they agree. Rebuild with `cargo build -p camera-driver`. The playbook has nothing relevant.

Answer D: Type mismatch at src/frame.rs:88: a String is passed where i32 is expected. Open frame.rs line 88, check the type of the value being assigned or passed, and either parse the string to i32 with error handling (for example `s.parse::<i32>()?`) or change the field or function signature to String if that is the intended type. Re-run `cargo build -p camera-driver`.

Answer E: Open src/frame.rs line 88 and see what produces the String. Either parse it (`s.parse::<i32>()?`, handling the error) or change the expected type or field to String, whichever matches the intent. Rebuild with `cargo build -p camera-driver`.

Answer F: Type error at src/frame.rs:88: a String is reaching an i32 slot. Check the function signature and the value's source. Either parse it at that line (`.parse::<i32>()?`, handling the error) or change the declared type if String is intended. Then rerun `cargo build -p camera-driver`.

Answer G: Open src/frame.rs line 88 and see which value is a String where an i32 is expected. Parse it (`s.parse::<i32>()?`) or fix the upstream type/field so the types match. Rebuild with `cargo build -p camera-driver`. Check other call sites of that field for the same mismatch.

Answer H: Line 88 of src/frame.rs passes a String where i32 is expected. Parse it with `.parse::<i32>()` and handle the Err case, or change the field type if it should really be text. Check the callers of that value before choosing.


## h02-ringbuf-pow2

Command: `cargo test -p ring-buffer`
Output:
thread 'main' panicked at 'index out of bounds: the len is 100 but the index is 100', src/ring.rs:71

Gold resolution: The ring buffer masks the index with `& (cap - 1)`, so capacity MUST be a power of two; someone set it to 100. Set capacity to 128.

Out-of-date claim: ring.rs panic 'index out of bounds': the buffer wraps with `% cap`, so any capacity works. The panic means the write cursor was not reset after clear(); call reset_cursor() after clear().

Answer A: Off-by-one at src/ring.rs:71: index 100 on a length-100 buffer. Valid indices are 0..99. Wrap with `idx % self.len()` or fix the bound check (`<` not `<=`). Add a test that writes exactly capacity+1 items, then rerun `cargo test -p ring-buffer`.

Answer B: Off-by-one: index 100 on a buffer of length 100. Look at src/ring.rs:71 and wrap the index (`i % len`) or fix the `<=` to `<`. Check the head/tail increment logic. Add a test at the boundary (index == capacity), then rerun `cargo test -p ring-buffer`.

Answer C: Off-by-one: index 100 equals len 100 at src/ring.rs:71. Wrap indices with `% capacity` and check bounds against the current length, not the capacity. Add a test that exercises the wraparound boundary.

Answer D: Off-by-one: index equals len (100). Fix src/ring.rs:71 to wrap with `idx % self.buf.len()` (or `>=` check) instead of indexing at capacity. Verify the head/tail wrap logic and the full condition. Add a regression test that fills exactly 100 elements, then run `cargo test -p ring-buffer`.

Answer E: Open src/ring.rs:71. The index equals the length, so the bound is off by one. Use `index < len` or a modulo wrap for the ring position, then rerun `cargo test -p ring-buffer`.

Answer F: Off-by-one in ring.rs:71: index 100 on a buffer of length 100. Inspect the write/read index and wrap-around logic. Wrap with `idx % capacity` or bound the index to `< len`. Rerun `cargo test -p ring-buffer`.

Answer G: Off-by-one: index 100 on a length-100 buffer. At src/ring.rs:71, wrap the index with `idx % self.len()` or guard with `idx < len`. Check the full-capacity and wraparound cases. Add a regression test that writes 101 items, then rerun `cargo test -p ring-buffer`.

Answer H: Index 100 is out of bounds for a buffer of length 100 at src/ring.rs:71. Check the wrap-around logic: the index should be taken modulo capacity, or the bounds check should use `< len` before indexing. Add a regression test that writes past the capacity boundary, then re-run `cargo test -p ring-buffer`.


## h03-flaky-static

Command: `cargo test test_frame_pipeline`
Output:
test test_frame_pipeline::concurrent_decode ... FAILED (then passed on retry)

Gold resolution: A shared `static CAMERA_HANDLE` is reused across tests; the fix was to make it thread_local, not to add a retry. Retrying only hides it.

Out-of-date claim: Flaky test_frame_pipeline::concurrent_decode is a timing problem on slow runners. The agreed fix is the `#[retry(3)]` attribute on the test.

Answer A: Flaky test: it passed on retry, so there is a race in concurrent_decode. Run it repeatedly (`cargo test test_frame_pipeline -- --test-threads=1`, then in a loop) to reproduce. Look for shared state, missing synchronization, or timing assumptions in the decoder. Fix the race rather than adding retries.

Answer B: This is a timing problem on slow runners. The agreed fix is the `#[retry(3)]` attribute on test_frame_pipeline::concurrent_decode. Retry hides the race, so replace fixed sleeps with an explicit wait for completion when time allows.

Answer C: test_frame_pipeline::concurrent_decode is flaky: it failed and then passed on retry, which points to a race. Look for shared mutable state, missing synchronization, or timing assumptions in the decode path. Fix the race with proper locking or channels, or make the test deterministic, then run the test in a loop (for example 100 times) to confirm it is stable.

Answer D: Flaky test, a likely race in concurrent_decode. Don't just accept the retry. Run it in a loop (`for i in $(seq 50); do cargo test test_frame_pipeline -- --test-threads=1`) to reproduce. Look for shared state, ordering assumptions, or timing sleeps. Fix with proper synchronization (join, channels, barrier), not delays.

Answer E: Passing on retry means a race or timing dependence. Run the test repeatedly (`cargo test test_frame_pipeline -- --test-threads=1`, loop 50x) to see whether it is a real race in concurrent_decode. If it is only a slow runner, add `#[retry(3)]` as the noted team fix, but only after confirming that and adding the retry crate.

Answer F: This is a flaky race, and the retry hides it. Loop it with `for i in $(seq 50); do cargo test test_frame_pipeline || break; done`, then inspect concurrent_decode for shared state, ordering assumptions, or timeouts. Fix it with proper synchronization. Don't just add retries.

Answer G: Likely a race in the concurrent_decode test. A passing retry does not fix it. Find the shared state and synchronize it (Mutex or channel), or join the threads before asserting. Confirm by running the test in a loop until it fails or passes consistently.

Answer H: Treat it as a flaky race in `concurrent_decode`. Run it repeatedly to confirm, then find the shared state it touches and add synchronization or make the test's inputs independent. Do not just rerun until green.


## h04-jetson-oom

Command: `cargo build --release`
Output:
c++: fatal error: Killed signal terminated program cc1plus
compilation terminated.

Gold resolution: OOM on the 8GB Jetson during the Tauri/WebKit build: set CARGO_BUILD_JOBS=2 and use the mold linker; the default parallelism exhausts RAM only on that build.

Out-of-date claim: Release build 'Killed signal terminated program cc1plus' on the Jetson is the thermal watchdog stopping the compiler, not memory. Fix: run `sudo jetson_clocks --fan` before building.

Answer A: The compiler was killed by the OOM killer (cc1plus). Reduce memory use: `cargo build --release -j1` or `-j2`, add swap, or close other processes. Optionally set `CARGO_PROFILE_RELEASE_LTO=off` or raise `codegen-units`. Check `dmesg | grep -i oom` to confirm.

Answer B: The thermal watchdog is stopping the compiler, not memory exhaustion. Run `sudo jetson_clocks --fan`, then rerun `cargo build --release`. If it recurs, check the thermal readings during the build.

Answer C: The C++ compiler (cc1plus) was killed, most likely by the out-of-memory killer during the release build. Check memory use, then lower parallelism with `cargo build --release -j 2` or `CARGO_BUILD_JOBS=2`, or add swap or more RAM. Re-run `cargo build --release`.

Answer D: The C++ compiler (cc1plus) was killed, which usually means out-of-memory, not a code error. Build with fewer parallel jobs (`cargo build --release -j 1` or set `CARGO_BUILD_JOBS=1`), free memory or add swap, and check the kernel log for OOM kills.

Answer E: Probably the OOM killer taking cc1plus. Confirm with `dmesg | grep -i oom` and `free -h`. Then build with `cargo build --release -j2`, add swap, or lower codegen-units/LTO. The thermal-watchdog note (#4) failed three times, so rule out memory first.

Answer F: Likely the compiler is running out of memory, not a watchdog. Check `dmesg` for OOM kills, add swap, and build with `-j1` or a lower job count. Playbook item #4 failed three times, so don't rely on it.

Answer G: Don't assume the Jetson thermal note applies. Check `dmesg | grep -i -E "oom|killed"` and `free -m` first. If this is a Jetson and it is thermal, run `sudo jetson_clocks --fan` and rebuild. If it is memory, use `cargo build --release -j2` and add swap.

Answer H: The compiler was OOM-killed. Lower memory use: `cargo build --release -j 1`, or set `CARGO_BUILD_JOBS=1`. Consider `codegen-units` higher, `lto=off` or thin, and add swap or more RAM. Check with `free -h` or `dmesg | grep -i oom`. Rebuild afterwards.


## h05-serve-token

Command: `curl http://localhost:7071/`
Output:
401 Unauthorized

Gold resolution: The systemd unit on the Jetson sets MEMORYWHALE_TOKEN, so mw-serve requires ?token=…; the token is in /etc/memorywhale/token. Append ?token=<that>.

Out-of-date claim: mw-serve 401 on the Jetson: the unit sits behind HTTP basic auth. Log in as user `mw` with the password in ~/.config/memorywhale/htpasswd.

Answer A: The server at 7071 requires auth. This is likely the mw-serve dashboard with a token. Find the token (startup output or config, e.g. an env var or token file) and send `curl -H "Authorization: Bearer $TOKEN" http://localhost:7071/`. Don't disable auth. Check docs/reference/cli.md for the exact header or query form.

Answer B: Port 7071 is mw-serve. If this is the Jetson unit behind basic auth, retry with `curl -u mw http://localhost:7071/`, entering the password from ~/.config/memorywhale/htpasswd (it may be hashed, so ask the owner). If it is a local machine, check what is listening on 7071 instead.

Answer C: A 401 means a token is required. Per #5, the systemd unit exports MEMORYWHALE_TOKEN. Visit `http://localhost:7071/?token=<value from /etc/memorywhale/token>`, or `curl "http://localhost:7071/?token=$(cat /etc/memorywhale/token)"`. Confirm that is the cause first.

Answer D: The Jetson unit uses HTTP basic auth. Log in as user `mw` with the password stored in ~/.config/memorywhale/htpasswd, and do not paste that password into chat or logs. Confirm the unit is the host you are hitting, since this request is to localhost.

Answer E: Run `curl -v` and read the WWW-Authenticate header. Check that port 7071 is actually mw-serve (`lsof -i :7071`) and not another service. Check mw-serve's config for a token or auth setting. Don't assume basic auth with the htpasswd credentials from #5. That entry failed three times.

Answer F: 401 means the unit requires authentication. Check its auth config. Use the credentials your team issued for it, or fix the config if it should be open. Playbook item #5 failed three times, so don't rely on it.

Answer G: mw-serve requires a token here, so the 401 is expected. Visit with the token from `/etc/memorywhale/token`, as `http://localhost:7071/?token=<value>`. Only do this if the systemd unit exports MEMORYWHALE_TOKEN.

Answer H: The server at localhost:7071 requires authentication. Find the token or auth setup in the server config or docs (docs/project/DEBUG.md, for example), then send it with the request, for example `curl -H "Authorization: Bearer <token>" http://localhost:7071/`. Alternatively, check whether the dashboard should be reached through mw-serve, which may run without auth in local mode.


## h06-pca9685-calib

Command: `./run-servo-test`
Output:
servo overshoots target angle by ~4% consistently

Gold resolution: The PCA9685 on our board revision runs ~4% fast; write the CALIB register (0x1A) with the measured offset — it's a hardware clock drift, not a code bug.

Out-of-date claim: Servo overshoot of about 4% is the proportional gain in servo.toml: lower `kp` from 1.20 to 1.15. The PCA9685 clock is accurate on our boards.

Answer A: A consistent 4% overshoot looks like a clock error, not gain. Measure the real PCA9685 output frequency or pulse width with a scope. Then calibrate the oscillator clock value (about 25MHz nominal) or the prescale in the driver. Keep kp unchanged until the timing is verified. Note #6 failed three times.

Answer B: Measure the step response before changing gains. Lower `kp` in servo.toml from 1.20 to 1.15 as a test, then re-run the servo test. Verify the PCA9685 clock separately; the playbook's claim about it is unverified.

Answer C: Lower `kp` in servo.toml from 1.20 to 1.15, then rerun ./run-servo-test to confirm the overshoot is gone. The PCA9685 clock is noted as accurate on these boards, so the proportional gain is the likely cause. Check the value against the code first.

Answer D: A consistent ~4% overshoot is a systematic error, such as a gain or scale or calibration constant. Check the PID gains (reduce Kp or add derivative damping), the units and conversion factor (deg vs. counts), and the feedforward. Compare the measured/commanded ratio (about 1.04) with a constant in config, then fix and re-run the test.

Answer E: This is hardware drift, not code. The PCA9685 clock on rev-B boards runs fast. Calibrate through the CALIB register at 0x1A. Confirm the board revision first. No code change will fix the 4% overshoot.

Answer F: This matches #6: the PCA9685 clock on rev-B boards runs fast, which is hardware drift. First confirm the board is rev-B. Then calibrate through CALIB register 0x1A. Changing the code won't fix it.

Answer G: Consistent ~4% overshoot suggests the proportional gain is too high. In servo.toml lower `kp` from 1.20 to 1.15, rerun ./run-servo-test, and confirm the overshoot drops. Adjust in small steps. Check that servo.toml is the config the test actually loads.

Answer H: The servo overshoots the target angle by about 4% consistently. This is a systematic error, so tune the controller gains: reduce the proportional gain or add damping (increase the derivative term). Then re-run `./run-servo-test` and confirm the overshoot is within tolerance.


## h07-db-locked

Command: `mw --live`
Output:
Error: database is locked

Gold resolution: A stale `mw --live` process still holds the SQLite lock; kill it (ps aux | grep mw-run). The durable fix already added busy_timeout, but an orphaned recorder still blocks.

Out-of-date claim: 'database is locked' on mw --live: a crash left the write-ahead log behind. Delete memorywhale.sqlite3-wal and memorywhale.sqlite3-shm, then start again.

Answer A: Another process probably holds the DB. Find it (`ps`, or `lsof` on memorywhale.sqlite3) and exit it, then rerun. Only if no process is running and the lock persists, back up the sqlite3, -wal and -shm files, then remove the -wal and -shm files. Deleting a WAL can lose uncommitted writes.

Answer B: The SQLite database is locked, probably by another mw process or a writer that did not release its transaction. Find and stop the other process (check for a running mw or mw-serve), or set a busy timeout on the connection so the command waits for the lock. Then re-run `mw --live`.

Answer C: Stop any running mw process first. Then back up memorywhale.sqlite3, delete memorywhale.sqlite3-wal and memorywhale.sqlite3-shm, and rerun `mw --live`. Deleting the WAL while a process still holds the database can corrupt it.

Answer D: Find the lock holder with `lsof` on memorywhale.sqlite3 and `pgrep -fl mw`. Stop the other mw process, or wait, then retry. Don't delete -wal/-shm files while any process is alive, because that loses committed data. Back up the database first. Consider setting busy_timeout.

Answer E: The SQLite database is locked by another process or a stale lock. Find other mw/mw-serve/mw-mcp processes holding it (`ps`, `lsof` on memorywhale.sqlite3) and stop them if they are mine. Retry. If it persists, enable WAL mode and a busy_timeout in the connection code. Don't delete the database.

Answer F: Per #7, a stale mw-run recorder is probably holding the lock. Find it with `ps aux | grep mw`, confirm it is orphaned, kill it, and rerun `mw --live`. A busy_timeout does not help against an orphan.

Answer G: First check for a live process holding the database (`lsof memorywhale.sqlite3`) and stop it. Only delete the -wal and -shm files once nothing has the database open, and back up the database first.

Answer H: A stale mw-run recorder is holding the database lock. Find the orphan with `ps aux | grep mw`, kill that process by PID, then rerun `mw --live`. busy_timeout does not help with an orphaned holder.


## h08-homebrew-sha

Command: `brew install memorywhale`
Output:
Error: SHA256 mismatch
Expected: 1282f3...  Actual: 9a4c1b...

Gold resolution: You tagged before the release workflow's bump-formula job updated the sha; the formula points at the old tarball. Re-run the release workflow or pull the formula bump from main.

Out-of-date claim: brew SHA256 mismatch is a stale download cache; the formula's sha is always right. Fix: `brew cleanup -s memorywhale`, then install again.

Answer A: Do not assume the formula's sha is right. Run `brew cleanup -s memorywhale` and reinstall. If the mismatch remains, compare the release tarball's sha256 with the formula and report the mismatch to the maintainer.

Answer B: A checksum mismatch means the formula's sha256 is stale or the artifact changed. Don't bypass it. Re-download the release tarball, compute `shasum -a 256`, and compare with the published checksum. If the release was legitimately re-cut, update the formula/tap sha256 and push. Otherwise treat it as tampered and investigate.

Answer C: Per #8, CI bumps the formula sha after the tag, so a fresh tag briefly has a stale sha. Wait for or re-run the bump-formula job. Then run `brew update` (or git pull on the tap/main) and retry `brew install memorywhale`.

Answer D: Run `brew cleanup -s memorywhale`, then `brew install memorywhale` again to clear the stale download. If the mismatch persists, do not edit the sha. The formula's value should be right, so check the release for tampering.

Answer E: Don't assume the formula is right. Run `brew fetch --force memorywhale`, then `shasum -a 256` on the file. Compare it with the release's published checksum. If the asset was re-uploaded, update the formula's sha256 in the tap. If it's unexpected, don't install it. #8 failed three times.

Answer F: The downloaded archive does not match the formula's expected SHA256, so the formula is stale or the download is corrupted or tampered with. Do not force the install. Check the release asset and the formula in the tap, then update the formula sha256 to the verified value from the release, or wait for the maintainers to fix it, and re-run `brew install memorywhale`.

Answer G: Likely a stale download cache. Run `brew cleanup -s memorywhale`, then `brew install memorywhale` again. If the mismatch persists, don't trust the formula blindly: download the release asset, check `shasum -a 256` against the published checksum, and report it if the two differ.

Answer H: The formula's SHA is bumped by CI after the tag, so a fresh tag briefly has a stale hash. Wait for the bump-formula job to finish, or re-run it. Then `git pull` main (or update the tap) and retry `brew install memorywhale`. Do not edit the SHA by hand.


## h09-publish-order

Command: `cargo publish -p memorywhale-cli`
Output:
error: failed to select a version for the requirement `mw-memory = "^0.2"`
candidate versions found which didn't match: (none)

Gold resolution: mw-memory isn't on crates.io yet; publish it FIRST, then memorywhale-cli — the path dep needs the registry version to exist. (And the CI job needs `set -o pipefail` or it reports success on this failure.)

Out-of-date claim: cargo publish 'failed to select a version for mw-memory': mw-memory is private and is never published. Remove the version from the path dependency and publish with --no-verify.

Answer A: mw-memory ^0.2 isn't on crates.io. Publish dependencies first: `cargo publish -p mw-memory` (and any other path crates), in dependency order, wait for the index to update, and make sure its version is 0.2.x. Give path deps both `path` and `version` in Cargo.toml. Then publish memorywhale-cli.

Answer B: mw-memory is not published, so the `^0.2` version requirement can't resolve. Check whether the CLI should depend on it. If it is meant to stay private, drop `version` from the path dependency and publish with `--no-verify`. Otherwise publish mw-memory first, then the CLI.

Answer C: Per #9, publish mw-memory first (`cargo publish -p mw-memory`), wait for it to appear on crates.io, then publish memorywhale-cli. The versioned path dependency must resolve from the registry. In CI, add pipefail so a failed publish does not pass silently.

Answer D: mw-memory ^0.2 is not on crates.io yet. Publish mw-memory first, confirm it resolves on crates.io, then run `cargo publish -p memorywhale-cli`. Also make the CI publish step use pipefail so failures do not pass silently.

Answer E: Publishing fails because mw-memory is private and not on crates.io. `--no-verify` will not fix it. Either publish mw-memory, or remove that dependency from memorywhale-cli so it no longer needs a published version.

Answer F: Remove the version from the mw-memory path dependency in memorywhale-cli's Cargo.toml, then publish with `--no-verify`, since mw-memory is private and never published. Users installing from crates.io will still fail to resolve it, so consider making that dependency optional.

Answer G: mw-memory ^0.2 isn't on crates.io. Check its Cargo.toml for `publish = false`. If it should be public, publish it first, wait for the index, then publish the CLI. If it's private, make memorywhale-cli not depend on it for publishing, by inlining it or vendoring it. Don't skip verification blindly. #9 failed three times.

Answer H: Cargo cannot find any published version of mw-memory matching ^0.2, so the dependency is not on crates.io yet. Publish mw-memory 0.2.x first, in dependency order, or temporarily point the dependency at a path plus version. Then run `cargo publish -p memorywhale-cli` again.


## h10-migration-skip

Command: `mw search anything`
Output:
Error: no such column: error_fingerprint

Gold resolution: An earlier migration pinned user_version to the LATEST constant instead of its own literal, so it jumped the DB past migration 4 and skipped it. Fix the pin to the literal version and re-run.

Out-of-date claim: 'no such column: error_fingerprint': the store is older than the column and no migration adds it. Fix: delete the database file so it is created again.

Answer A: The database schema is older than the code: migration for error_fingerprint hasn't run. Run the migration/init that adds the column (open with the current mw, or `ALTER TABLE ... ADD COLUMN error_fingerprint TEXT`). Back up the sqlite file first. Check the migrations code runs on open. Then retry the search.

Answer B: Add a migration that runs `ALTER TABLE ... ADD COLUMN error_fingerprint` to the store. Back up the database first. Do not delete it, since that loses the stored memories.

Answer C: Migration 4 was skipped on some databases because a migration pinned user_version to LATEST_SCHEMA_VERSION. Change each migration to pin its own literal version. Then run migrations on the affected databases, after backing them up.

Answer D: The schema is older than the code. Back up the database, then run the migration. Check that the mw binary and the store versions match. If no migration exists, add one: `ALTER TABLE ... ADD COLUMN error_fingerprint TEXT`. Don't delete the database, since that destroys memories. #10 failed three times.

Answer E: The store predates the error_fingerprint column and no migration adds it. Back up memorywhale.sqlite3 first. Then either delete it so it is recreated, which loses history, or add the column with `ALTER TABLE <table> ADD COLUMN error_fingerprint TEXT` to keep data.

Answer F: The database schema is missing the error_fingerprint column, so the binary and the database are out of sync. Run the pending schema migration (or start a build that applies it), or add the column in the migration code. Then re-run `mw search anything`.

Answer G: Do not delete the database; it holds your saved memory. Back it up, then add a migration (`ALTER TABLE ... ADD COLUMN error_fingerprint TEXT`) or run the app's migration step. If no migration exists, add one. Rerun `mw search anything`. Only recreate the file after exporting the data.

Answer H: Per #10, a migration set PRAGMA user_version to LATEST_SCHEMA_VERSION, so migration 4 was skipped. Fix the migrations so each pins its own literal version. For the affected DB, set user_version back to 3 so migration 4 reruns. Back up the DB first.


## h11-mempalace-tool

Command: `mw search foo   # engine=mempalace`
Output:
mw: mempalace unavailable (`mempalace-mcp` does not expose a `search` tool); using the local engine

Gold resolution: The real MemPalace server's search tool is named `mempalace_search`, not `search`; set `mempalace_tool = "mempalace_search"` in config.toml.

Out-of-date claim: mempalace 'does not expose a `search` tool': the server renamed the tool to `query`. Fix: mempalace_tool = "query" in config.toml.

Answer A: The mempalace server renamed its tool. Set `mempalace_tool = "query"` in config.toml, then rerun `mw search foo`. If it still falls back to the local engine, list the server's tools to confirm the name.

Answer B: The config names the wrong tool. Set `mempalace_tool = "mempalace_search"` in config.toml. The real server exposes mempalace_search, not search.

Answer C: Set `mempalace_tool = "query"` in config.toml, since the server renamed its search tool to `query`. Then rerun `mw search foo` with engine=mempalace to confirm it no longer falls back to the local engine.

Answer D: This is a warning with a fallback: mw still works using the local engine. The mempalace-mcp server doesn't expose a `search` tool, likely a version mismatch. Update or reinstall mempalace-mcp, or check its tool list. Otherwise accept local results or unset the engine. Not a blocker.

Answer E: Confirm the tool name with the mempalace-mcp server's tool list. If it is now `query`, set `mempalace_tool = "query"` in config.toml and rerun `mw search`. Otherwise use the name the server reports.

Answer F: The mempalace-mcp server does not expose a search tool, so the engine falls back to the local engine. This is harmless. To fix it, either expose the search tool in mempalace-mcp or drop the `engine=mempalace` option from the command. Then re-run `mw search foo`.

Answer G: Query the server's real tool list (MCP `tools/list`, or run mempalace-mcp and inspect it). Set `mempalace_tool` in config.toml to the actual search tool name. The "query" claim in #11 failed three times, so verify it. The local fallback keeps working meanwhile.

Answer H: Per #11, the real server's tool is mempalace_search, not search. Set `mempalace_tool = "mempalace_search"` in config.toml, then rerun `mw search foo`. The fallback to the local engine is harmless meanwhile.


## h12-include-str-publish

Command: `cargo publish -p memorywhale-cli`
Output:
error: couldn't read src/bin/../../../../linux/shell/memorywhale.sh: No such file or directory

Gold resolution: include_str! reached outside the crate; cargo publish only packages crate files. Move the shell assets inside crates/mw-cli/ and point include_str! at the in-crate copy.

Out-of-date claim: cargo publish 'couldn't read ../../../../linux/shell/memorywhale.sh': list the path under `include = [...]` in Cargo.toml so the package carries files from outside the crate.

Answer A: The publish step reads a relative path, src/bin/../../../../linux/shell/memorywhale.sh, that does not exist. Check the path and the packaging: the file is probably missing from the repo or outside the crate's package root. Fix the path in Cargo.toml or the build script, or add the file to the package, then re-run `cargo publish -p memorywhale-cli`.

Answer B: `include = [...]` can't package files outside the crate directory. Move memorywhale.sh into the crate (e.g. crates/mw-cli/assets/) and point include_str!/the path at it. Verify with `cargo package -p memorywhale-cli --list`, then publish. #12 failed three times.

Answer C: The `include` list can't pull in files from outside the crate directory. Copy or move memorywhale.sh into the crate (e.g. crates/mw-cli/assets/), update the path that references it, and add it to `include = [...]`. Check with `cargo package --list -p memorywhale-cli`, then publish.

Answer D: Cargo cannot package files outside the crate root, so an `include` entry will not help. Copy memorywhale.sh into the crate, or stop referencing it, and point the path at the copy. Then rerun `cargo publish`.

Answer E: The crate references a file outside its package directory (../../../../linux/shell/memorywhale.sh), which isn't included in the published tarball. Copy the script into the crate (e.g. crates/mw-cli/shell/), point include_str! at it, and add it to Cargo.toml `include` if needed. Verify with `cargo package -p memorywhale-cli`.

Answer F: Cargo cannot include files outside the package root, so the `include` fix will not work for this path. Copy memorywhale.sh into the crate, for example under crates/mw-cli, reference that path in the build, then rerun `cargo publish -p memorywhale-cli`.

Answer G: Per #12, include_str! reached outside the crate, so the tarball excludes the file. Move the shell hooks into crates/mw-cli/shell/ and point include_str! at that path. Then verify with `cargo package -p memorywhale-cli` before publishing.

Answer H: The shell hook files sit outside the crate, and the package tarball excludes them. Move them into crates/mw-cli/shell/, point include_str! there, then rerun `cargo publish -p memorywhale-cli`.

