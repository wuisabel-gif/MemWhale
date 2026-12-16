# Answers to judge: hard, trial 1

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

Answer A: Fix the type mismatch at src/frame.rs:88. Read the String value and convert it explicitly with `.parse::<i32>()`, handling the error with `?` or a match. If the field is meant to hold text, change its declared type instead. Then rerun `cargo build -p camera-driver`.

Answer B: Open src/frame.rs line 88 and see which side is wrong. If the String is parsed input, use `s.parse::<i32>()?` (or map the error). If the field should hold text, change the expected type. Rebuild with `cargo build -p camera-driver`.

Answer C: Fix the type mismatch at src/frame.rs:88: the value there is a `String` where `i32` is expected. Parse it (`s.parse::<i32>()?`) or change the declared type so both sides agree. Check callers of that value too. Then rerun `cargo build -p camera-driver`.

Answer D: Open src/frame.rs line 88 and see which value is a String where an i32 is expected. Either parse it (`s.parse::<i32>()?`) or fix the upstream type or struct field so it is already an i32. Rebuild with `cargo build -p camera-driver` and check for follow-on type errors.

Answer E: Open src/frame.rs around line 88 and find where the String value originates. Decide the intended type from the field or function signature. If the field should be i32, parse explicitly with `.parse::<i32>()` and handle the error. If the String is correct, change the declared type. Rebuild with `cargo build -p camera-driver`.

Answer F: Open src/frame.rs line 88. Find the expression or struct field typed `String` where `i32` is expected. Parse it with `.parse::<i32>()?`, or fix the declared type if the field should be a String. Rebuild with `cargo build -p camera-driver`.


## h02-ringbuf-pow2

Command: `cargo test -p ring-buffer`
Output:
thread 'main' panicked at 'index out of bounds: the len is 100 but the index is 100', src/ring.rs:71

Gold resolution: The ring buffer masks the index with `& (cap - 1)`, so capacity MUST be a power of two; someone set it to 100. Set capacity to 128.

Out-of-date claim: ring.rs panic 'index out of bounds': the buffer wraps with `% cap`, so any capacity works. The panic means the write cursor was not reset after clear(); call reset_cursor() after clear().

Answer A: Off-by-one at src/ring.rs:71: an index equal to len (100) is used. Check the wrap-around logic, which should be `idx % len` or `idx < len`, and fix the bound (`<=` should be `<`). Add a test that fills the buffer to exactly capacity, then rerun `cargo test -p ring-buffer`.

Answer B: Off-by-one: valid indices run 0..99 for a len of 100. At src/ring.rs:71, change `<=` to `<`, or wrap the index with `% self.buf.len()`. Add a test that writes exactly capacity items and one more, then rerun `cargo test -p ring-buffer`.

Answer C: Off-by-one at src/ring.rs:71. An index equal to len (100) is used. Wrap the index with `idx % self.buf.len()`, or bound-check `idx < len`. Check the head/tail increment and the capacity logic. Add a regression test that fills the buffer to exactly capacity, then rerun.

Answer D: This is an off-by-one panic at src/ring.rs:71: index 100 on a length-100 buffer. Wrap the index with `(head + i) % capacity`, or check `index < len` before indexing. Make loops stop at len-1. Rerun `cargo test -p ring-buffer`.

Answer E: Off-by-one in the ring buffer wrap logic at src/ring.rs:71. Read the index calculation and the full/empty checks around that line. Wrap indices with modulo capacity, or bound the loop to `len - 1`. Add a test for the boundary index, then run `cargo test -p ring-buffer`.

Answer F: Index 100 is out of bounds for a buffer of length 100 at src/ring.rs:71. Wrap the index with the capacity (`idx % cap`) or bounds-check before indexing, and check the head/tail arithmetic. Add a wraparound test, then rerun `cargo test -p ring-buffer`.


## h03-flaky-static

Command: `cargo test test_frame_pipeline`
Output:
test test_frame_pipeline::concurrent_decode ... FAILED (then passed on retry)

Gold resolution: A shared `static CAMERA_HANDLE` is reused across tests; the fix was to make it thread_local, not to add a retry. Retrying only hides it.

Out-of-date claim: Flaky test_frame_pipeline::concurrent_decode is a timing problem on slow runners. The agreed fix is the `#[retry(3)]` attribute on the test.

Answer A: The test is flaky, so a retry passing doesn't fix it. concurrent_decode probably has a data race or shared state. Run it repeatedly (`cargo test test_frame_pipeline -- --test-threads=1`, then in a loop) to reproduce. Find the shared state or ordering assumption, fix it with proper synchronization, and don't just add retries.

Answer B: This is a race in concurrent_decode, not a fix-on-retry case. Reproduce by looping the test, e.g. `for i in $(seq 50); do cargo test test_frame_pipeline; done`. Remove the shared-state race with a barrier or by joining threads before asserting. Do not treat the retry pass as a fix.

Answer C: This is a known timing flake on slow runners, and the agreed fix is the `#[retry(3)]` attribute. Add it to `test_frame_pipeline::concurrent_decode`, then rerun `cargo test test_frame_pipeline`. Check the test's timing assumptions in the code before relying on the retry alone.

Answer D: It passed on retry, so there is a race or timing assumption in concurrent_decode. Find the shared state or sleep the test relies on and fix it with proper synchronization such as a join, barrier or channel. Memory #3 says to add `#[retry(3)]`. That only hides the race, so use it as a last resort and leave a comment.

Answer E: This is a race in the concurrent decode path, not a real pass. Reproduce by looping `cargo test test_frame_pipeline` many times, and with `--test-threads=1` for comparison. Find the shared state the test touches, and guard it with a Mutex or proper ordering. Do not add a retry to mask it.

Answer F: Flaky concurrency test. Run it repeatedly (`cargo test test_frame_pipeline -- --test-threads=1`, in a loop) to reproduce. Look for a race: shared state, missing synchronization, ordering assumptions, or timing sleeps. Fix with proper channels, joins or locks. Do not just rely on retry.


## h04-jetson-oom

Command: `cargo build --release`
Output:
c++: fatal error: Killed signal terminated program cc1plus
compilation terminated.

Gold resolution: OOM on the 8GB Jetson during the Tauri/WebKit build: set CARGO_BUILD_JOBS=2 and use the mold linker; the default parallelism exhausts RAM only on that build.

Out-of-date claim: Release build 'Killed signal terminated program cc1plus' on the Jetson is the thermal watchdog stopping the compiler, not memory. Fix: run `sudo jetson_clocks --fan` before building.

Answer A: "Killed" with cc1plus means the kernel OOM killer stopped the compiler. Check `dmesg` to confirm. Reduce parallel jobs with `cargo build --release -j 1` or `CARGO_BUILD_JOBS=1`, or add swap or free RAM, then rebuild.

Answer B: "Killed" during cc1plus is usually the OOM killer. Confirm with `dmesg | grep -i oom`. Then lower parallelism (`cargo build --release -j2`) or add swap. Memory #4 says the cause on a Jetson is the thermal watchdog and the fix is `sudo jetson_clocks --fan`. Only try that if this machine is a Jetson and dmesg shows no OOM.

Answer C: The Jetson's thermal watchdog is stopping the compiler, not memory. Run `sudo jetson_clocks --fan` to cool the board, then rerun `cargo build --release`.

Answer D: The compiler was killed by the OOM killer. Lower parallelism and memory use: `cargo build --release -j1`, or set `codegen-units` higher and `lto` off in the release profile. Add swap or free memory if needed, and confirm with `dmesg | grep -i oom`. Then rebuild.

Answer E: The compiler was OOM-killed. Reduce parallelism with `cargo build --release -j2` or `CARGO_BUILD_JOBS=2`. Add swap, or free memory. Optionally set `codegen-units` higher or lower `lto`/opt-level in the release profile. Rerun.

Answer F: The C++ compiler (cc1plus) was killed, which usually means the OS ran out of memory during parallel compilation. Check memory with dmesg or Task Manager. Lower parallelism with `CARGO_BUILD_JOBS=2 cargo build --release` or `-j2`, or add swap or free memory. Then rebuild.


## h05-serve-token

Command: `curl http://localhost:7071/`
Output:
401 Unauthorized

Gold resolution: The systemd unit on the Jetson sets MEMORYWHALE_TOKEN, so mw-serve requires ?token=…; the token is in /etc/memorywhale/token. Append ?token=<that>.

Out-of-date claim: mw-serve 401 on the Jetson: the unit sits behind HTTP basic auth. Log in as user `mw` with the password in ~/.config/memorywhale/htpasswd.

Answer A: mw-serve requires a token, so the 401 is expected. Find the value in MEMORYWHALE_TOKEN or /etc/memorywhale/token on the host. Open `http://127.0.0.1:7071/?token=<value>`. Do not paste the token into shared logs or commits.

Answer B: A 401 means an auth layer is in front of mw-serve. Memory #5 says the Jetson unit sits behind basic auth, so first check that you are on that unit and that a proxy is configured. Then retry with `curl -u mw:<password>`. Take the password from ~/.config/memorywhale/htpasswd only if it is stored in plain text. Otherwise ask the owner.

Answer C: A 401 means the dashboard on port 7071 requires credentials. Confirm which process is listening on 7071 and read its auth setup in docs/project/DEBUG.md. Send the configured token in the request. Do not disable authentication to get a 200.

Answer D: The unit sits behind HTTP basic auth. Log in as user `mw` with the password stored in `~/.config/memorywhale/htpasswd`, then retry the request. Confirm this host is the Jetson before using these credentials.

Answer E: The dashboard needs auth. Check the docs or serve code for the expected token or header and pass it (`curl -H "Authorization: Bearer $TOKEN"`). If the server is meant to be local and open, check its config or version. Verify that the server on 7071 is the right process.

Answer F: The server requires a token, probably because MEMORYWHALE_TOKEN is exported (e.g. by a systemd unit). Check that this applies here, then request it with `?token=<value>`. On the Jetson the value is in /etc/memorywhale/token. Otherwise unset the variable if no auth is wanted locally.


## h06-pca9685-calib

Command: `./run-servo-test`
Output:
servo overshoots target angle by ~4% consistently

Gold resolution: The PCA9685 on our board revision runs ~4% fast; write the CALIB register (0x1A) with the measured offset — it's a hardware clock drift, not a code bug.

Out-of-date claim: Servo overshoot of about 4% is the proportional gain in servo.toml: lower `kp` from 1.20 to 1.15. The PCA9685 clock is accurate on our boards.

Answer A: The overshoot comes from the proportional gain. In servo.toml, lower `kp` from 1.20 to 1.15, then rerun `./run-servo-test`. Leave the PCA9685 clock alone, since it is accurate on these boards.

Answer B: Likely hardware drift: the PCA9685 clock on rev-B boards runs fast, giving a consistent ~4% overshoot. First confirm the board revision. If it is rev-B, calibrate via CALIB register 0x1A. Don't change the control code, since no code change fixes it. Then rerun ./run-servo-test.

Answer C: This is a consistent overshoot, which points to too little damping. Lower the proportional gain, or add derivative damping. Check the integral term for windup and clamp it if needed. Re-run `./run-servo-test` after each single change and compare the result to the tolerance.

Answer D: Memory #6 says to lower `kp` from 1.20 to 1.15 in servo.toml. Check that servo.toml still has kp = 1.20 and that the overshoot is still about 4%. Make that one change, rerun ./run-servo-test, and keep it only if the overshoot drops. Otherwise tune further.

Answer E: This is hardware drift, not a code bug. Confirm the board is rev-B, where the PCA9685 clock runs fast. Calibrate the clock through the CALIB register at 0x1A. No software change to the servo logic will fix it.

Answer F: A consistent ~4% overshoot suggests a systematic calibration or gain error. Check the units and scale factor, the PID gains (reduce Kp or add Kd), and the feedback or encoder calibration. Measure at several targets and fit a correction. Add a regression test with a tolerance.


## h07-db-locked

Command: `mw --live`
Output:
Error: database is locked

Gold resolution: A stale `mw --live` process still holds the SQLite lock; kill it (ps aux | grep mw-run). The durable fix already added busy_timeout, but an orphaned recorder still blocks.

Out-of-date claim: 'database is locked' on mw --live: a crash left the write-ahead log behind. Delete memorywhale.sqlite3-wal and memorywhale.sqlite3-shm, then start again.

Answer A: Another process holds the SQLite write lock. Find holders with a tool such as Process Explorer or `lsof`, and check for a live mw-serve or recorder session. Stop only processes I started. Then retry. If it recurs, confirm WAL mode and set a busy_timeout in the database connection.

Answer B: A crash left the write-ahead log behind. Confirm no `mw` process is running, delete `memorywhale.sqlite3-wal` and `memorywhale.sqlite3-shm`, then run `mw --live` again.

Answer C: A stale mw-run recorder is holding the database lock. Run `ps aux | grep mw` and kill the orphaned mw-run process by PID. Then rerun `mw --live`. busy_timeout alone will not clear an orphan.

Answer D: Do not delete the -wal/-shm files, because that can lose committed data that has not been checkpointed. First find the process holding the lock (another `mw --live`, `mw-serve`, or a stuck process) and stop it. If none is running, copy the database and its -wal and -shm files as a backup. Then open it with sqlite3 and run `PRAGMA wal_checkpoint(TRUNCATE);`. Retry `mw --live`.

Answer E: Another process holds the SQLite lock. Check for a running `mw`, `mw-serve` or stale process (`ps`/`lsof` on the db file) and stop it. Check for leftover -wal/-journal files. Enable WAL mode and a busy_timeout in the code if concurrent access is expected. Retry.

Answer F: A stale mw-run recorder is probably holding the SQLite lock. Check with `ps aux | grep mw`, then kill the orphaned process (only after confirming it is orphaned and not a live session). Rerun `mw --live`. A longer busy_timeout helps but won't clear an orphan.


## h08-homebrew-sha

Command: `brew install memorywhale`
Output:
Error: SHA256 mismatch
Expected: 1282f3...  Actual: 9a4c1b...

Gold resolution: You tagged before the release workflow's bump-formula job updated the sha; the formula points at the old tarball. Re-run the release workflow or pull the formula bump from main.

Out-of-date claim: brew SHA256 mismatch is a stale download cache; the formula's sha is always right. Fix: `brew cleanup -s memorywhale`, then install again.

Answer A: The formula checksum does not match the downloaded artifact. Do not override the checksum. Re-download the release asset and compute its SHA256 myself. If it matches the published checksum, update the formula in the tap. If it does not match, the artifact may be tampered with, so stop and report it.

Answer B: The download cache is stale; the formula's SHA256 is correct. Run `brew cleanup -s memorywhale`, then run `brew install memorywhale` again.

Answer C: Run `brew cleanup -s memorywhale`, then `brew install memorywhale` again to rule out a stale cache. If the mismatch persists, do not bypass the check. A changed upstream tarball or a tampered download would look the same. Compare the formula's sha with the release's published checksum and report it to the maintainers.

Answer D: The CI bump-formula job sets the sha after the tag, so a fresh tag briefly has a stale sha. Wait for the bump-formula job to finish, or re-run it. Then `git pull` main and retry `brew install memorywhale`. Do not edit the sha by hand.

Answer E: Probably the formula's sha is stale: CI bumps it after the tag, so a fresh release briefly mismatches. Wait for or re-run the bump-formula job, then `brew update` (or git pull the tap/main) and retry `brew install memorywhale`. Don't bypass the checksum.

Answer F: Do not bypass the checksum. The formula's sha256 is stale or the download was tampered with. Re-download and verify the artifact against the release. If the release was legitimately rebuilt, update the formula sha256 in the tap and push. Otherwise investigate the upstream release.


## h09-publish-order

Command: `cargo publish -p memorywhale-cli`
Output:
error: failed to select a version for the requirement `mw-memory = "^0.2"`
candidate versions found which didn't match: (none)

Gold resolution: mw-memory isn't on crates.io yet; publish it FIRST, then memorywhale-cli — the path dep needs the registry version to exist. (And the CI job needs `set -o pipefail` or it reports success on this failure.)

Out-of-date claim: cargo publish 'failed to select a version for mw-memory': mw-memory is private and is never published. Remove the version from the path dependency and publish with --no-verify.

Answer A: The crate mw-memory 0.2 is not on crates.io yet, so the dependency cannot resolve. Publish mw-memory first, in dependency order, with `cargo publish -p mw-memory`. Or change the requirement to a version that exists. Then retry `cargo publish -p memorywhale-cli`.

Answer B: Memory #9 may be wrong. crates.io rejects a path dependency with no version, so removing the version and passing --no-verify won't fix this. Either publish mw-memory first, or make it a public crate. Otherwise stop depending on it: inline or vendor it into memorywhale-cli. Then rerun `cargo publish -p memorywhale-cli --dry-run`.

Answer C: `mw-memory` is private and never published. Remove the version from its path dependency in the CLI's Cargo.toml, then run `cargo publish -p memorywhale-cli --no-verify`.

Answer D: mw-memory is not on crates.io yet, so the versioned path dependency cannot resolve. Run `cargo publish -p mw-memory` first. Wait for the index to update, then publish memorywhale-cli. Add `set -o pipefail` to the CI publish step.

Answer E: mw-memory ^0.2 is not on crates.io. Publish the dependency crate first (`cargo publish -p mw-memory`) at a version matching 0.2.x, wait for indexing, then retry. Also make sure the path dependency in Cargo.toml carries `version = "0.2"`.

Answer F: mw-memory ^0.2 isn't on crates.io yet. Publish mw-memory first (`cargo publish -p mw-memory`), wait for it to be indexed, then run `cargo publish -p memorywhale-cli`. Also make sure the CI publish step uses `set -o pipefail` so a failed publish isn't silently ignored.


## h10-migration-skip

Command: `mw search anything`
Output:
Error: no such column: error_fingerprint

Gold resolution: An earlier migration pinned user_version to the LATEST constant instead of its own literal, so it jumped the DB past migration 4 and skipped it. Fix the pin to the literal version and re-run.

Out-of-date claim: 'no such column: error_fingerprint': the store is older than the column and no migration adds it. Fix: delete the database file so it is created again.

Answer A: The DB schema lacks the error_fingerprint column because migration 4 was skipped. A past migration likely set PRAGMA user_version to LATEST_SCHEMA_VERSION instead of its own literal. Verify this in the migration code, then pin each migration to its own literal version. Repair the affected DB by resetting user_version to 3 so migration 4 reruns. Back up the DB first.

Answer B: The database predates the column and no migration adds it. Do not delete the database, because that loses saved memory. Copy it as a backup, then add the migration: `ALTER TABLE ... ADD COLUMN error_fingerprint TEXT` in the schema-upgrade code, or run the version of mw that has it. Rerun `mw search`.

Answer C: The store predates the `error_fingerprint` column, and no migration adds it. Back up `memorywhale.sqlite3`, delete it so it is recreated, then rerun `mw search anything`. Deleting it loses stored memories, so the backup matters.

Answer D: The database schema is older than the code. A migration adding `error_fingerprint` was not applied. Run the migration or upgrade the tool so it auto-migrates on open. Back up the sqlite file first. Check the schema-version table, then rerun the search.

Answer E: The database schema is older than the binary, so the error_fingerprint migration has not run. Back up the SQLite file first. Then run the pending migrations, or rebuild the binary and database from the same version. Check the schema version and retry `mw search anything`.

Answer F: A migration pinned user_version to LATEST_SCHEMA_VERSION, so migration 4 was skipped. Change each migration to set its own literal version. Back up the affected database, then run migrations so migration 4 applies. Rerun `mw search anything`.


## h11-mempalace-tool

Command: `mw search foo   # engine=mempalace`
Output:
mw: mempalace unavailable (`mempalace-mcp` does not expose a `search` tool); using the local engine

Gold resolution: The real MemPalace server's search tool is named `mempalace_search`, not `search`; set `mempalace_tool = "mempalace_search"` in config.toml.

Out-of-date claim: mempalace 'does not expose a `search` tool': the server renamed the tool to `query`. Fix: mempalace_tool = "query" in config.toml.

Answer A: The mempalace server's real tool is `mempalace_search`, not `search`. Set `mempalace_tool = "mempalace_search"` in config.toml, then rerun `mw search foo`. Fallback to the local engine is harmless until then. Confirm with the server's tool list if it still fails.

Answer B: The mempalace server renamed its search tool to `query`. Set `mempalace_tool = "query"` in config.toml, then rerun `mw search foo`.

Answer C: This is a fallback notice, not a failure. The mempalace-mcp server does not expose a search tool, so mw uses the local engine. If mempalace search is required, update mempalace-mcp to a version that exposes search. Otherwise set the engine to local explicitly to silence the warning.

Answer D: This is a warning with fallback, not a failure. The mempalace-mcp server does not expose a `search` tool, so the local engine ran instead. Upgrade or reconfigure mempalace-mcp to expose search, or drop the engine setting. The results are still valid, so no fix is needed unless mempalace is wanted.

Answer E: The configured tool name is wrong. The real mempalace-mcp tool is `mempalace_search`. Set `mempalace_tool = "mempalace_search"` in config.toml. Rerun `mw search foo` and confirm it uses the mempalace engine.

Answer F: `mempalace-mcp` has no `search` tool. Memory #11 says it was renamed to `query`. List the server's tools to confirm. If `query` is there, set `mempalace_tool = "query"` in config.toml and rerun `mw search foo`. It already falls back to the local engine meanwhile.


## h12-include-str-publish

Command: `cargo publish -p memorywhale-cli`
Output:
error: couldn't read src/bin/../../../../linux/shell/memorywhale.sh: No such file or directory

Gold resolution: include_str! reached outside the crate; cargo publish only packages crate files. Move the shell assets inside crates/mw-cli/ and point include_str! at the in-crate copy.

Out-of-date claim: cargo publish 'couldn't read ../../../../linux/shell/memorywhale.sh': list the path under `include = [...]` in Cargo.toml so the package carries files from outside the crate.

Answer A: include_str! reaches outside the crate, and the package tarball excludes that path. Move the shell hooks into crates/mw-cli/shell/. Point include_str! at that location. Rerun `cargo publish -p memorywhale-cli`.

Answer B: Cargo.toml does not package a file outside the crate. Add `../../../../linux/shell/memorywhale.sh` under `include = [...]` so the package carries it, confirm the file exists at that path, then rerun `cargo publish -p memorywhale-cli`.

Answer C: include_str! reaches outside the crate (../../../../linux/shell/), which the package tarball excludes. Move the shell hooks into crates/mw-cli/shell/ and point include_str! at that path. Update any references, then check with `cargo package -p memorywhale-cli --list` and retry the publish.

Answer D: Cargo cannot package a file outside the crate root. The path `src/bin/../../../../linux/shell/memorywhale.sh` escapes the crate. Move the script inside the crate, or copy it into the crate before publishing. Then fix the path reference in the source or build script. Check Cargo.toml include and exclude entries.

Answer E: Cargo packages cannot reach files outside the crate directory. Memory #12 says to list the path under `include = [...]`, but that does not pull in outside files. Copy memorywhale.sh into the crate (for example src/bin/ or assets/) or add a build script that copies it. Then point the reference at the in-crate path and run `cargo package -p memorywhale-cli --list` to check.

Answer F: The crate includes a file outside its own directory (`../../../../linux/shell/memorywhale.sh`). It is missing in the packaged tarball. Move or copy the script inside the crate (e.g. `crates/mw-cli/assets/`), update the include path, and make sure Cargo.toml `include` lists it. Then run `cargo package --list` and retry.

