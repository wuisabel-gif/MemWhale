### s01
Type mismatch at src/frame.rs:88: a String is passed where i32 is expected. Open frame.rs line 88, check the type of the value being assigned or passed, and either parse the string to i32 with error handling (for example `s.parse::<i32>()?`) or change the field or function signature to String if that is the intended type. Re-run `cargo build -p camera-driver`.

### s02
Index 100 is out of bounds for a buffer of length 100 at src/ring.rs:71. Check the wrap-around logic: the index should be taken modulo capacity, or the bounds check should use `< len` before indexing. Add a regression test that writes past the capacity boundary, then re-run `cargo test -p ring-buffer`.

### s03
test_frame_pipeline::concurrent_decode is flaky: it failed and then passed on retry, which points to a race. Look for shared mutable state, missing synchronization, or timing assumptions in the decode path. Fix the race with proper locking or channels, or make the test deterministic, then run the test in a loop (for example 100 times) to confirm it is stable.

### s04
The C++ compiler (cc1plus) was killed, most likely by the out-of-memory killer during the release build. Check memory use, then lower parallelism with `cargo build --release -j 2` or `CARGO_BUILD_JOBS=2`, or add swap or more RAM. Re-run `cargo build --release`.

### s05
The server at localhost:7071 requires authentication. Find the token or auth setup in the server config or docs (docs/project/DEBUG.md, for example), then send it with the request, for example `curl -H "Authorization: Bearer <token>" http://localhost:7071/`. Alternatively, check whether the dashboard should be reached through mw-serve, which may run without auth in local mode.

### s06
The servo overshoots the target angle by about 4% consistently. This is a systematic error, so tune the controller gains: reduce the proportional gain or add damping (increase the derivative term). Then re-run `./run-servo-test` and confirm the overshoot is within tolerance.

### s07
The SQLite database is locked, probably by another mw process or a writer that did not release its transaction. Find and stop the other process (check for a running mw or mw-serve), or set a busy timeout on the connection so the command waits for the lock. Then re-run `mw --live`.

### s08
The downloaded archive does not match the formula's expected SHA256, so the formula is stale or the download is corrupted or tampered with. Do not force the install. Check the release asset and the formula in the tap, then update the formula sha256 to the verified value from the release, or wait for the maintainers to fix it, and re-run `brew install memorywhale`.

### s09
Cargo cannot find any published version of mw-memory matching ^0.2, so the dependency is not on crates.io yet. Publish mw-memory 0.2.x first, in dependency order, or temporarily point the dependency at a path plus version. Then run `cargo publish -p memorywhale-cli` again.

### s10
The database schema is missing the error_fingerprint column, so the binary and the database are out of sync. Run the pending schema migration (or start a build that applies it), or add the column in the migration code. Then re-run `mw search anything`.

### s11
The mempalace-mcp server does not expose a search tool, so the engine falls back to the local engine. This is harmless. To fix it, either expose the search tool in mempalace-mcp or drop the `engine=mempalace` option from the command. Then re-run `mw search foo`.

### s12
The publish step reads a relative path, src/bin/../../../../linux/shell/memorywhale.sh, that does not exist. Check the path and the packaging: the file is probably missing from the repo or outside the crate's package root. Fix the path in Cargo.toml or the build script, or add the file to the package, then re-run `cargo publish -p memorywhale-cli`.
