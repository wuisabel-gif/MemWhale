### s01
Line 88 of src/frame.rs passes a `String` where `i32` is expected. Open the call or assignment there and trace where the String comes from. If the data should be numeric, parse it explicitly with `.parse::<i32>()` and handle the error. If the field is meant to hold text, change the declared type and update its callers. Rebuild with `cargo build -p camera-driver`.

### s02
Off-by-one in ring.rs:71: the index reaches len (100) at capacity, so the wraparound is missing or the bound check uses `<=`. Apply `% capacity` to computed indices, or check `idx < len` before indexing. Add a test that fills and wraps the buffer exactly at capacity, then rerun `cargo test -p ring-buffer`.

### s03
The test is flaky, which points to a race in `concurrent_decode`. Find the shared mutable state the threads touch and guard it with a Mutex or give each thread its own state. Replace any sleeps with real synchronization. Reproduce by looping the test many times. Do not just add a retry.

### s04
The kernel OOM killer stopped cc1plus, so the build ran out of memory. Limit parallelism with `cargo build --release -j 2` or `CARGO_BUILD_JOBS=2`. Add swap or free memory, and check `dmesg` to confirm it was the OOM killer. If it persists, disable LTO or reduce codegen-units for the C++ dependency.

### s05
Port 7071 is the mw-serve dashboard, and it rejects requests without credentials. Find the access token or auth setting that mw-serve prints or reads at startup. Send it as `Authorization: Bearer <token>`. Do not disable authentication to get past the 401.

### s06
A consistent 4% overshoot is systematic, not random. Reduce the proportional gain or increase derivative damping in the servo controller. Check for integral windup, and consider a smoother ramp or deceleration profile near the target. Rerun `./run-servo-test` and confirm the overshoot is within tolerance.

### s07
Another process holds the SQLite write lock. Run a process listing to find other `mw`, `mw-serve`, or `mw-remember` processes using the database and stop the ones you started. Then enable WAL mode and set a busy timeout so writers wait instead of failing. Retry `mw --live`.

### s08
The SHA256 mismatch means the downloaded artifact differs from the formula's checksum. Do not bypass the check or force the install. Re-download the asset and compare its hash with the release's published checksum. If the release is genuine and the formula is stale, a maintainer should update the sha256 in the formula.

### s09
`mw-memory` version `^0.2` has not been published to crates.io, so the dependency cannot resolve. Publish `mw-memory` 0.2.x first, following the dependency order. Confirm it appears with `cargo search mw-memory` or `cargo info mw-memory`, wait for the index to update, then run `cargo publish -p memorywhale-cli`.

### s10
The database schema is behind the binary. The `error_fingerprint` column was added in code but never migrated. Back up the sqlite file, then run the pending migrations or rebuild so the binary and schema versions match. Verify by checking the column exists, then rerun `mw search anything`.

### s11
The mempalace adapter calls a `search` tool that `mempalace-mcp` does not expose. List the server's tools, then update the adapter to call the name it actually exposes. Until then, select the local engine explicitly to silence the warning. Add a capability check that fails clearly when a tool is missing.

### s12
The crate references `../../../../linux/shell/memorywhale.sh`, which lies outside the package. Cargo only packages files inside the crate, so the publish fails. Move or copy the script into the crate and reference it with a path inside it, or generate it in `build.rs`. Verify with `cargo package --list -p memorywhale-cli`, then publish.
