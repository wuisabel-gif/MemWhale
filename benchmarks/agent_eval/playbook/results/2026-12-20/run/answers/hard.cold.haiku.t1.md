### s01
Open src/frame.rs around line 88 and find where the String value originates. Decide the intended type from the field or function signature. If the field should be i32, parse explicitly with `.parse::<i32>()` and handle the error. If the String is correct, change the declared type. Rebuild with `cargo build -p camera-driver`.

### s02
Off-by-one in the ring buffer wrap logic at src/ring.rs:71. Read the index calculation and the full/empty checks around that line. Wrap indices with modulo capacity, or bound the loop to `len - 1`. Add a test for the boundary index, then run `cargo test -p ring-buffer`.

### s03
This is a race in the concurrent decode path, not a real pass. Reproduce by looping `cargo test test_frame_pipeline` many times, and with `--test-threads=1` for comparison. Find the shared state the test touches, and guard it with a Mutex or proper ordering. Do not add a retry to mask it.

### s04
The C++ compiler (cc1plus) was killed, which usually means the OS ran out of memory during parallel compilation. Check memory with dmesg or Task Manager. Lower parallelism with `CARGO_BUILD_JOBS=2 cargo build --release` or `-j2`, or add swap or free memory. Then rebuild.

### s05
A 401 means the dashboard on port 7071 requires credentials. Confirm which process is listening on 7071 and read its auth setup in docs/project/DEBUG.md. Send the configured token in the request. Do not disable authentication to get a 200.

### s06
This is a consistent overshoot, which points to too little damping. Lower the proportional gain, or add derivative damping. Check the integral term for windup and clamp it if needed. Re-run `./run-servo-test` after each single change and compare the result to the tolerance.

### s07
Another process holds the SQLite write lock. Find holders with a tool such as Process Explorer or `lsof`, and check for a live mw-serve or recorder session. Stop only processes I started. Then retry. If it recurs, confirm WAL mode and set a busy_timeout in the database connection.

### s08
The formula checksum does not match the downloaded artifact. Do not override the checksum. Re-download the release asset and compute its SHA256 myself. If it matches the published checksum, update the formula in the tap. If it does not match, the artifact may be tampered with, so stop and report it.

### s09
The crate mw-memory 0.2 is not on crates.io yet, so the dependency cannot resolve. Publish mw-memory first, in dependency order, with `cargo publish -p mw-memory`. Or change the requirement to a version that exists. Then retry `cargo publish -p memorywhale-cli`.

### s10
The database schema is older than the binary, so the error_fingerprint migration has not run. Back up the SQLite file first. Then run the pending migrations, or rebuild the binary and database from the same version. Check the schema version and retry `mw search anything`.

### s11
This is a fallback notice, not a failure. The mempalace-mcp server does not expose a search tool, so mw uses the local engine. If mempalace search is required, update mempalace-mcp to a version that exposes search. Otherwise set the engine to local explicitly to silence the warning.

### s12
Cargo cannot package a file outside the crate root. The path `src/bin/../../../../linux/shell/memorywhale.sh` escapes the crate. Move the script inside the crate, or copy it into the crate before publishing. Then fix the path reference in the source or build script. Check Cargo.toml include and exclude entries.
