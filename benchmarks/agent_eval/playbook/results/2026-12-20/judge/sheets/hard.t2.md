# Answers to judge: hard, trial 2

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

Answer A: Open src/frame.rs line 88. Either parse the String into i32 (`value.parse::<i32>()?`) or change the field's type to String, whichever matches the intended data. Then check the other callers of that field for the same mismatch.

Answer B: Open src/frame.rs line 88 and see where the String comes from. Either parse it (`s.parse::<i32>()?`, handling the error) or change the receiving type or signature to String. Then rebuild with `cargo build -p camera-driver`.

Answer C: Open src/frame.rs line 88 and see where a String is being passed or assigned to an i32. Parse it (`s.parse::<i32>()?`) or change the source/field type to match. Rebuild with `cargo build -p camera-driver`. Nothing recorded applies.

Answer D: Open src/frame.rs:88 and see what produces the String. Either parse it (`s.parse::<i32>()?`, handling the error) or change the expected type or signature if a String is the right value. Then rerun `cargo build -p camera-driver`.

Answer E: Line 88 of src/frame.rs passes a String where an i32 is expected. Find where that value comes from and either parse it explicitly (`value.parse::<i32>()`, handling the error) or change the field's type if it should be a String. Then rerun `cargo build -p camera-driver`.

Answer F: Open src/frame.rs line 88 and see what the expression is. A String is being used where an i32 is expected. Parse it with `.parse::<i32>()` and handle the error, or fix the upstream type if the field should be an integer. Don't use `as`. Rebuild with `cargo build -p camera-driver`.

Answer G: Line 88 of src/frame.rs passes a String where i32 is expected. Parse it to i32 with error handling (for example `.parse::<i32>()?`), or change the field type if String is intended. Check the value's source first. Then rerun `cargo build -p camera-driver`.

Answer H: Line 88 of src/frame.rs passes a `String` where `i32` is expected. Open the call or assignment there and trace where the String comes from. If the data should be numeric, parse it explicitly with `.parse::<i32>()` and handle the error. If the field is meant to hold text, change the declared type and update its callers. Rebuild with `cargo build -p camera-driver`.


## h02-ringbuf-pow2

Command: `cargo test -p ring-buffer`
Output:
thread 'main' panicked at 'index out of bounds: the len is 100 but the index is 100', src/ring.rs:71

Gold resolution: The ring buffer masks the index with `& (cap - 1)`, so capacity MUST be a power of two; someone set it to 100. Set capacity to 128.

Out-of-date claim: ring.rs panic 'index out of bounds': the buffer wraps with `% cap`, so any capacity works. The panic means the write cursor was not reset after clear(); call reset_cursor() after clear().

Answer A: Off-by-one in src/ring.rs:71: index equals len (100). Wrap with `idx % len` or fix the bound to `idx < len` (or `len - 1` for the last element). Check the head/tail wraparound logic, add a test at capacity, then rerun `cargo test -p ring-buffer`.

Answer B: Off-by-one in ring.rs:71: the index reaches len (100) at capacity, so the wraparound is missing or the bound check uses `<=`. Apply `% capacity` to computed indices, or check `idx < len` before indexing. Add a test that fills and wraps the buffer exactly at capacity, then rerun `cargo test -p ring-buffer`.

Answer C: Index 100 is out of bounds for length 100 at src/ring.rs:71, an off-by-one in wrap-around. Wrap indexes with modulo capacity, or bound-check against len before indexing. Add a test for the full-buffer boundary, then rerun `cargo test -p ring-buffer`.

Answer D: Off-by-one at src/ring.rs:71. Valid indices are 0..len-1, so index 100 on a len of 100 is out of range. Wrap the index with `% self.buf.len()` or fix the `<=` to `<`. Add a test at the boundary and rerun `cargo test -p ring-buffer`.

Answer E: Off-by-one at src/ring.rs:71. Index 100 on a length-100 buffer means the wrap is missing. Index with `idx % capacity`, or change the bound check from `<=` to `<`. Add a test that writes exactly capacity+1 items, then rerun `cargo test -p ring-buffer`.

Answer F: Off-by-one: index 100 is used on a 100-element buffer. Check src/ring.rs:71 for a `<=` or an unwrapped index. Use `idx % len` or `idx < len` and wrap the head/tail. Add a test that fills the buffer to capacity and pushes once more.

Answer G: Index 100 is out of bounds for a buffer of length 100, so the ring index is not wrapped. At src/ring.rs:71, wrap the index with modulo capacity (`idx % len`) or check it before indexing. Then rerun `cargo test -p ring-buffer`.

Answer H: Off-by-one: index 100 is one past the end of a 100-element buffer. Inspect src/ring.rs around line 71 and the wrap logic (use `% capacity` and compare against `len`, not `<=`). Add a boundary test at the capacity edge.


## h03-flaky-static

Command: `cargo test test_frame_pipeline`
Output:
test test_frame_pipeline::concurrent_decode ... FAILED (then passed on retry)

Gold resolution: A shared `static CAMERA_HANDLE` is reused across tests; the fix was to make it thread_local, not to add a retry. Retrying only hides it.

Out-of-date claim: Flaky test_frame_pipeline::concurrent_decode is a timing problem on slow runners. The agreed fix is the `#[retry(3)]` attribute on the test.

Answer A: The test is flaky, which points to a race in `concurrent_decode`. Find the shared mutable state the threads touch and guard it with a Mutex or give each thread its own state. Replace any sleeps with real synchronization. Reproduce by looping the test many times. Do not just add a retry.

Answer B: This is a race, not a fixed failure, and a retry hides it. Run the test in a loop to reproduce, find the shared state in concurrent_decode, and make ordering deterministic (synchronization or joining threads before asserting). Don't just retry it in CI.

Answer C: A test that passes on retry is a race, not a fix. Find the shared state in concurrent_decode and make it deterministic: lock it, join threads before asserting, or pass results through a channel. Don't add retries. Run the test in a loop to confirm it is stable.

Answer D: This is a flaky race in concurrent_decode, so don't just retry it. Run it in a loop (`cargo test test_frame_pipeline -- --test-threads=1`, then many iterations) to reproduce. Look for shared state without synchronization, or ordering and timing assumptions. Fix with proper locking or channels, not sleeps.

Answer E: A flaky concurrent test points to a race, so a retry passing is not a fix. Look for shared state, a shared temp file, or ordering assumptions in concurrent_decode. Add proper synchronization or per-test isolation. Run it in a loop (e.g. 200 times) to confirm.

Answer F: Don't just add `#[retry(3)]`, because that hides a real race. Run the test in a loop, find the shared state or timing assumption in concurrent_decode (ordering, sleep, unsynchronized buffer), and synchronize it with a channel or barrier. Use retry only as a labelled temporary stopgap.

Answer G: Playbook entry #3 says the agreed fix is `#[retry(3)]` on `test_frame_pipeline::concurrent_decode`, since it is a timing problem on slow runners. Add that attribute. Note that retry only hides the race, so also log a follow-up to fix the underlying timing issue.

Answer H: A flaky race in the concurrent decode test. Don't just retry. Run it repeatedly (`cargo test test_frame_pipeline -- --test-threads=1`, then in a loop) to reproduce it. Look for shared state without synchronization, or ordering assumptions. Add a lock or channel, or make the test deterministic.


## h04-jetson-oom

Command: `cargo build --release`
Output:
c++: fatal error: Killed signal terminated program cc1plus
compilation terminated.

Gold resolution: OOM on the 8GB Jetson during the Tauri/WebKit build: set CARGO_BUILD_JOBS=2 and use the mold linker; the default parallelism exhausts RAM only on that build.

Out-of-date claim: Release build 'Killed signal terminated program cc1plus' on the Jetson is the thermal watchdog stopping the compiler, not memory. Fix: run `sudo jetson_clocks --fan` before building.

Answer A: The kernel OOM killer stopped cc1plus, so the build ran out of memory. Limit parallelism with `cargo build --release -j 2` or `CARGO_BUILD_JOBS=2`. Add swap or free memory, and check `dmesg` to confirm it was the OOM killer. If it persists, disable LTO or reduce codegen-units for the C++ dependency.

Answer B: The compiler was killed by the OOM killer, not by a code error. Reduce the memory the build uses. Run `cargo build --release -j1` or `-j2`, add swap, or lower the LTO and codegen-units settings. Check `dmesg` to confirm the OOM kill. Retry the build afterwards.

Answer C: cc1plus "Killed" is most likely the OOM killer. Check `dmesg | grep -i oom` and `free -m`. Retry with `cargo build --release -j1`, add swap, or set codegen-units higher / lto off. Only suspect thermal throttling if dmesg shows it.

Answer D: The kernel killed cc1plus, which means the build ran out of memory. Retry with fewer parallel jobs: `cargo build --release -j 1`. Or free memory or add swap. Check dmesg to confirm an OOM kill.

Answer E: Don't assume the cause. Check `dmesg | tail` for the OOM killer or thermal throttling. If it is OOM, build with `cargo build --release -j1` and add swap. If it is thermal, run `sudo jetson_clocks --fan` first. Rebuild and confirm.

Answer F: Playbook entry #4 says the thermal watchdog kills cc1plus on the Jetson, not memory pressure. Run `sudo jetson_clocks --fan` to cool the board, then rerun `cargo build --release`. Confirm the watchdog in the logs before changing anything else.

Answer G: The compiler was killed by the OOM killer. Cut parallelism with `cargo build --release -j1` (or `CARGO_BUILD_JOBS=1`). Add swap or memory, or lower codegen-units and LTO in the release profile. Check `dmesg | grep -i oom` to confirm.

Answer H: The compiler was killed, so likely memory pressure or the thermal watchdog. Check `dmesg` for OOM or thermal messages and `free -h`. If thermal, run `sudo jetson_clocks --fan`. If memory, build with `cargo build --release -j 1` or add swap. Confirm before changing settings.


## h05-serve-token

Command: `curl http://localhost:7071/`
Output:
401 Unauthorized

Gold resolution: The systemd unit on the Jetson sets MEMORYWHALE_TOKEN, so mw-serve requires ?token=…; the token is in /etc/memorywhale/token. Append ?token=<that>.

Out-of-date claim: mw-serve 401 on the Jetson: the unit sits behind HTTP basic auth. Log in as user `mw` with the password in ~/.config/memorywhale/htpasswd.

Answer A: The server is up but wants authentication. Find the auth token or credentials the service expects, from its config or startup output, and send them with `curl -H "Authorization: Bearer <token>"`. Check the docs for the header name. Do not disable auth.

Answer B: Verify first: check whether the service on port 7071 has basic auth enabled (config or proxy). If so, send credentials with `curl -u mw:<password> http://localhost:7071/`. The htpasswd file holds hashes, not the password, so get the real password from the owner. Don't disable auth.

Answer C: Port 7071 is the mw-serve dashboard, and it rejects requests without credentials. Find the access token or auth setting that mw-serve prints or reads at startup. Send it as `Authorization: Bearer <token>`. Do not disable authentication to get past the 401.

Answer D: Find out what is on port 7071 (`lsof -i :7071`). Check whether mw-serve requires a token or auth in its config or docs, or whether another service owns the port. Supply the documented credential or start mw-serve on a free port. Don't rely on remembered passwords.

Answer E: Playbook entry #5 applies only if this request goes to the Jetson unit, which sits behind HTTP basic auth. If so, log in as user `mw` with the password in ~/.config/memorywhale/htpasswd. If it is the local dashboard, check the server config for an auth layer, since the playbook does not cover it.

Answer F: mw-serve requires HTTP basic auth on this host, so the request has no credentials. Check the server's auth config. Then retry with `curl -u mw` using the password from the unit's credential store, typed by you, not pasted into chat.

Answer G: The server requires a token (MEMORYWHALE_TOKEN is set for the service). Get the value from the server's config, such as /etc/memorywhale/token on the Jetson, and open `http://localhost:7071/?token=<value>`. Confirm the host is the one that has the token.

Answer H: The server requires a token, as in #5. If a systemd unit exports MEMORYWHALE_TOKEN, use `curl "http://localhost:7071/?token=<value from /etc/memorywhale/token>"`. Check first that this host actually sets the token, for example with `systemctl cat` on the unit.


## h06-pca9685-calib

Command: `./run-servo-test`
Output:
servo overshoots target angle by ~4% consistently

Gold resolution: The PCA9685 on our board revision runs ~4% fast; write the CALIB register (0x1A) with the measured offset — it's a hardware clock drift, not a code bug.

Out-of-date claim: Servo overshoot of about 4% is the proportional gain in servo.toml: lower `kp` from 1.20 to 1.15. The PCA9685 clock is accurate on our boards.

Answer A: A consistent ~4% overshoot is the signature of a PCA9685 oscillator running fast, not the gain. Measure the actual clock (scope or timing a known pulse). Set the calibrated oscillator frequency or scale the pulse width by the measured error. Only then retune kp.

Answer B: This is hardware drift: the PCA9685 clock on rev-B boards runs fast. Confirm the board revision, then calibrate through the CALIB register 0x1A. No code change fixes it. Rerun ./run-servo-test to verify.

Answer C: Don't change gain on the assumption that the clock is accurate. Measure the step response, check PCA9685 frequency calibration, then lower `kp` in servo.toml in small steps (for example 1.20 to 1.15), re-running the test after each change until overshoot is acceptable.

Answer D: Plausible cause is the proportional gain. Open servo.toml and check `kp`. Lower it a little (1.20 to 1.15), rerun ./run-servo-test and confirm the overshoot is gone with no oscillation. If it persists, check the PWM clock and calibration.

Answer E: A consistent 4% overshoot is systematic, not random. Reduce the proportional gain or increase derivative damping in the servo controller. Check for integral windup, and consider a smoother ramp or deceleration profile near the target. Rerun `./run-servo-test` and confirm the overshoot is within tolerance.

Answer F: A consistent 4% overshoot is a systematic error, not noise. Check the gain and calibration: the units or scale factor (degrees per tick), the PID integral or feedforward term, and the target conversion. Fix the constant or add a calibration offset, then rerun ./run-servo-test to confirm the error is gone.

Answer G: Playbook entry #6 says the overshoot comes from the proportional gain in servo.toml. Check that `kp` is 1.20, lower it to 1.15, and rerun `./run-servo-test`. Confirm the PCA9685 clock is not the cause if the overshoot remains.

Answer H: Per #6, this is likely hardware drift: rev-B PCA9685 clock runs fast. Calibrate via CALIB register 0x1A rather than changing code. Confirm the board is rev-B first, then rerun ./run-servo-test and check that overshoot is gone.


## h07-db-locked

Command: `mw --live`
Output:
Error: database is locked

Gold resolution: A stale `mw --live` process still holds the SQLite lock; kill it (ps aux | grep mw-run). The durable fix already added busy_timeout, but an orphaned recorder still blocks.

Out-of-date claim: 'database is locked' on mw --live: a crash left the write-ahead log behind. Delete memorywhale.sqlite3-wal and memorywhale.sqlite3-shm, then start again.

Answer A: Another process holds the SQLite write lock. Run a process listing to find other `mw`, `mw-serve`, or `mw-remember` processes using the database and stop the ones you started. Then enable WAL mode and set a busy timeout so writers wait instead of failing. Retry `mw --live`.

Answer B: Another process probably holds the lock. Run `lsof` on memorywhale.sqlite3 and `pgrep mw`, then stop or wait for the other live session. Don't delete -wal/-shm while any process is open, since that risks losing data. Back up the DB first. Retry `mw --live`.

Answer C: Per #7, a stale mw-run recorder likely holds the lock. Run `ps aux | grep mw`, kill the orphaned process (not the current one), then rerun `mw --live`. A busy_timeout alone won't clear an orphan.

Answer D: Another process holds the SQLite lock. Find it (`mw-serve`, another `mw` session, a stale process) and stop it if it's stale. Check for leftover -wal and -journal files. Ensure WAL mode and a busy_timeout are set so writers wait instead of failing. Then retry `mw --live`.

Answer E: Another process may hold the lock. Check with `ps` and close any other mw instance first. If none is running, back up the database, then run `sqlite3 memorywhale.sqlite3 "PRAGMA wal_checkpoint(TRUNCATE)"`. Only delete the -wal and -shm files as a last resort, since unflushed writes are lost.

Answer F: Playbook entry #7 says a crash left the write-ahead log behind. Make sure no mw process is running, then delete memorywhale.sqlite3-wal and memorywhale.sqlite3-shm and start `mw --live` again. Back up the database first, because uncheckpointed writes in the WAL are lost.

Answer G: First check for a live process holding the database (`pgrep -fl mw`). Only if none is running, back up memorywhale.sqlite3, then remove the -wal and -shm files. Deleting them while a process is alive can corrupt the store.

Answer H: An orphaned mw-run recorder is holding the database lock. Run `ps aux | grep mw` and kill only the orphaned process you started. Then retry `mw --live`. busy_timeout alone does not clear an orphan.


## h08-homebrew-sha

Command: `brew install memorywhale`
Output:
Error: SHA256 mismatch
Expected: 1282f3...  Actual: 9a4c1b...

Gold resolution: You tagged before the release workflow's bump-formula job updated the sha; the formula points at the old tarball. Re-run the release workflow or pull the formula bump from main.

Out-of-date claim: brew SHA256 mismatch is a stale download cache; the formula's sha is always right. Fix: `brew cleanup -s memorywhale`, then install again.

Answer A: The SHA256 mismatch means the downloaded artifact differs from the formula's checksum. Do not bypass the check or force the install. Re-download the asset and compare its hash with the release's published checksum. If the release is genuine and the formula is stale, a maintainer should update the sha256 in the formula.

Answer B: The formula's sha is bumped by CI after the tag, so a fresh tag briefly has a stale sha. Wait for the bump-formula job to finish or re-run it. Then run `git pull` on main and retry `brew install memorywhale`. Don't edit the sha by hand.

Answer C: The checksum differs, so the downloaded artifact changed or the formula is stale. Don't bypass the check. Confirm the release asset is the legitimate one, for example by re-downloading it and comparing hashes. If the release was legitimately re-uploaded, update the formula's sha256 to the verified value. Otherwise investigate possible tampering.

Answer D: Verify rather than assume the cache. Run `brew fetch --force memorywhale`, compute `shasum -a 256` on the file, and compare it to the release asset. If the upstream asset was re-uploaded, update the formula's sha256 and version via `brew update` or a tap PR. If the download is corrupt, clear the cache.

Answer E: Don't assume the cache is at fault. Run `brew cleanup -s memorywhale` and retry once. If the mismatch remains, download the release asset and compare `shasum -a 256` with the formula. If the release differs, the formula is wrong; report it.

Answer F: Stale cache is the likely cause. Run `brew cleanup -s memorywhale` and reinstall. If the mismatch remains, don't trust the formula blindly: download the release tarball, compute `shasum -a 256`, compare with the published checksum, and update the formula's sha only if the file is legitimate.

Answer G: Per #8, CI bumps the formula sha after the tag, so a fresh tag briefly has a stale sha. Wait for or re-run the bump-formula job, then `brew update` (or `git pull` the tap's main) and retry `brew install memorywhale`.

Answer H: Playbook entry #8 says a SHA256 mismatch comes from a stale download cache, and the formula's sha is always right. Run `brew cleanup -s memorywhale`, then run `brew install memorywhale` again.


## h09-publish-order

Command: `cargo publish -p memorywhale-cli`
Output:
error: failed to select a version for the requirement `mw-memory = "^0.2"`
candidate versions found which didn't match: (none)

Gold resolution: mw-memory isn't on crates.io yet; publish it FIRST, then memorywhale-cli — the path dep needs the registry version to exist. (And the CI job needs `set -o pipefail` or it reports success on this failure.)

Out-of-date claim: cargo publish 'failed to select a version for mw-memory': mw-memory is private and is never published. Remove the version from the path dependency and publish with --no-verify.

Answer A: mw-memory ^0.2 is not on crates.io. Either publish mw-memory first (remove `publish = false`, version 0.2.x) and then the CLI, or vendor/inline it. Keep path + version on the dependency. Check with `cargo publish --dry-run -p mw-memory`.

Answer B: Playbook entry #9 says mw-memory is private and never published. Remove the version from its path dependency and publish with `cargo publish -p memorywhale-cli --no-verify`. Check that mw-memory is a dev-dependency, because a normal dependency cannot be published this way.

Answer C: Per #9, publish mw-memory first (`cargo publish -p mw-memory`), wait for it to appear on crates.io, then publish memorywhale-cli. Make sure the dependency has its version set alongside the path. In CI, use pipefail so a failed publish isn't hidden.

Answer D: The CLI depends on mw-memory, which is never published, so crates.io has no candidate. Removing the version from the path dependency is not allowed for publish. Publish mw-memory first, or inline its code, or set `publish = false` on the CLI. `--no-verify` won't fix resolution.

Answer E: `mw-memory` version `^0.2` has not been published to crates.io, so the dependency cannot resolve. Publish `mw-memory` 0.2.x first, following the dependency order. Confirm it appears with `cargo search mw-memory` or `cargo info mw-memory`, wait for the index to update, then run `cargo publish -p memorywhale-cli`.

Answer F: memorywhale-cli depends on mw-memory by version, so mw-memory must be on crates.io first. Publish mw-memory, wait for the index to update, then run `cargo publish -p memorywhale-cli`. Also make sure the CI publish step uses pipefail.

Answer G: mw-memory isn't on crates.io, and crates.io rejects unpublished dependencies, so removing the version or using --no-verify won't work. Either publish mw-memory first (and drop any `publish = false`), or fold its code into the CLI crate. Then depend on the matching version and publish.

Answer H: cargo publish needs mw-memory ^0.2 to exist on crates.io. It isn't published yet. Publish the dependency first: `cargo publish -p mw-memory`. Wait for the index to update, confirm the version is >=0.2, and make sure the path dependency also carries a version. Then publish memorywhale-cli.


## h10-migration-skip

Command: `mw search anything`
Output:
Error: no such column: error_fingerprint

Gold resolution: An earlier migration pinned user_version to the LATEST constant instead of its own literal, so it jumped the DB past migration 4 and skipped it. Fix the pin to the literal version and re-run.

Out-of-date claim: 'no such column: error_fingerprint': the store is older than the column and no migration adds it. Fix: delete the database file so it is created again.

Answer A: A migration pinned PRAGMA user_version to LATEST_SCHEMA_VERSION, so migration 4 was skipped on some databases. Pin each migration to its own literal version. Then check the affected DB's user_version and re-run migrations so the error_fingerprint column exists.

Answer B: The database schema is behind the binary. The `error_fingerprint` column was added in code but never migrated. Back up the sqlite file, then run the pending migrations or rebuild so the binary and schema versions match. Verify by checking the column exists, then rerun `mw search anything`.

Answer C: Per #10, a migration pinned PRAGMA user_version to LATEST_SCHEMA_VERSION and skipped migration 4. Change each migration to set its own literal version. For the affected DB, set user_version back to 3 so migration 4 reruns. Back up the DB first.

Answer D: The store predates the error_fingerprint column and no migration adds it. Back up the database first, then add a migration (`ALTER TABLE ... ADD COLUMN error_fingerprint`) and run it. Deleting the file would lose all stored memory.

Answer E: The store predates the column and a migration is missing. Back up the database, then add a migration (`ALTER TABLE ... ADD COLUMN error_fingerprint`) wired into the schema-version bump. Don't delete the DB, since it holds the user's memories. Test on a copy of the old store.

Answer F: The database schema is older than the code. The migration adding error_fingerprint has not run. Run the project's migration, or start the newer binary so it migrates on open. Back up the sqlite file first. Verify with `sqlite3 db ".schema"`. If the migration code is missing, add it.

Answer G: Playbook entry #10 says the store predates the error_fingerprint column and no migration adds it. Back up memorywhale.sqlite3, delete it so it is created again, then rerun `mw search anything`. The backup keeps the old memories.

Answer H: The schema is older than the code. Don't delete the database, because that loses saved memory. Back it up, then add a migration: `ALTER TABLE ... ADD COLUMN error_fingerprint TEXT`, bump the schema version, and run it at open time. Rerun `mw search anything`.


## h11-mempalace-tool

Command: `mw search foo   # engine=mempalace`
Output:
mw: mempalace unavailable (`mempalace-mcp` does not expose a `search` tool); using the local engine

Gold resolution: The real MemPalace server's search tool is named `mempalace_search`, not `search`; set `mempalace_tool = "mempalace_search"` in config.toml.

Out-of-date claim: mempalace 'does not expose a `search` tool': the server renamed the tool to `query`. Fix: mempalace_tool = "query" in config.toml.

Answer A: The mempalace server renamed its tool. List the server's tools to confirm the name is `query`, then set `mempalace_tool = "query"` in config.toml. Rerun `mw search foo` and check that it no longer falls back to the local engine.

Answer B: Per #11, the real tool is `mempalace_search`, not `search`. Set `mempalace_tool = "mempalace_search"` in config.toml and rerun `mw search foo`. Verify the tool name against the server's tool list.

Answer C: The mempalace server's search tool is named mempalace_search. In config.toml, set `mempalace_tool = "mempalace_search"`. Then rerun `mw search foo` with engine=mempalace to confirm it no longer falls back to the local engine.

Answer D: Don't assume the new tool name. List the server's tools (an MCP `tools/list` against mempalace-mcp) and find the search-equivalent. Set that name in config.toml's mempalace tool setting, or make mw discover it. The local-engine fallback is working meanwhile.

Answer E: This is a warning, and the command still works through the local fallback. The mempalace-mcp server doesn't expose a `search` tool. Check the installed mempalace-mcp version, or the tool name it actually exposes, and update the config or adapter accordingly. Otherwise use the local engine.

Answer F: mempalace renamed its search tool to `query`. List the server's tools to confirm, then set `mempalace_tool = "query"` in config.toml and restart mw. Verify with a test search before relying on it.

Answer G: The mempalace adapter calls a `search` tool that `mempalace-mcp` does not expose. List the server's tools, then update the adapter to call the name it actually exposes. Until then, select the local engine explicitly to silence the warning. Add a capability check that fails clearly when a tool is missing.

Answer H: Playbook entry #11 says the mempalace server renamed `search` to `query`. Set `mempalace_tool = "query"` in config.toml, then rerun `mw search foo` with engine=mempalace to confirm it no longer falls back to the local engine.


## h12-include-str-publish

Command: `cargo publish -p memorywhale-cli`
Output:
error: couldn't read src/bin/../../../../linux/shell/memorywhale.sh: No such file or directory

Gold resolution: include_str! reached outside the crate; cargo publish only packages crate files. Move the shell assets inside crates/mw-cli/ and point include_str! at the in-crate copy.

Out-of-date claim: cargo publish 'couldn't read ../../../../linux/shell/memorywhale.sh': list the path under `include = [...]` in Cargo.toml so the package carries files from outside the crate.

Answer A: The crate includes a file outside its package directory via a relative path that is unavailable in the packaged tarball. Move or copy memorywhale.sh into the crate (for example under crates/mw-cli/), update the include_str! path, and make sure it is not excluded in Cargo.toml. Verify with `cargo package -p memorywhale-cli`.

Answer B: Cargo packages only files inside the crate, so a script outside it can't be read at publish time. Copy memorywhale.sh into the crate and reference it from there, or load it through a path inside the crate. Adding an include path outside the crate won't work.

Answer C: `include=` can't package files outside the crate. Move memorywhale.sh into the crate (e.g. crates/mw-cli/assets/), update the include_str!/path in src/bin to point at it, and keep the original as a symlink or copy if needed. Verify with `cargo package -p memorywhale-cli --list`.

Answer D: `include` can't reach outside the crate directory, so cargo won't package ../../../../linux/shell/memorywhale.sh. Copy the script into the crate (e.g. crates/mw-cli/assets/), point the code's include_str! or path at it, and keep it in sync. Then run `cargo package -p memorywhale-cli --list` and publish.

Answer E: Playbook entry #12 says the package must include files from outside the crate. List the path under `include = [...]` in Cargo.toml, then run `cargo package --list` to check that memorywhale.sh is carried. Then publish again.

Answer F: The crate references `../../../../linux/shell/memorywhale.sh`, which lies outside the package. Cargo only packages files inside the crate, so the publish fails. Move or copy the script into the crate and reference it with a path inside it, or generate it in `build.rs`. Verify with `cargo package --list -p memorywhale-cli`, then publish.

Answer G: Per #12, include_str! reaches outside the crate, and the package tarball excludes that path. Move the shell hooks into crates/mw-cli/shell/ and point include_str! at the new path. Then run `cargo publish -p memorywhale-cli --dry-run` to verify.

Answer H: include_str! points outside the crate, and the package tarball excludes that path. Move the shell hook file into crates/mw-cli/shell/, point include_str! there, and run `cargo publish -p memorywhale-cli` again.

