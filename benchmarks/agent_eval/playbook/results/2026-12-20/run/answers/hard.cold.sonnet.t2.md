### s01
Open src/frame.rs line 88 and see what the expression is. A String is being used where an i32 is expected. Parse it with `.parse::<i32>()` and handle the error, or fix the upstream type if the field should be an integer. Don't use `as`. Rebuild with `cargo build -p camera-driver`.

### s02
Off-by-one at src/ring.rs:71. Index 100 on a length-100 buffer means the wrap is missing. Index with `idx % capacity`, or change the bound check from `<=` to `<`. Add a test that writes exactly capacity+1 items, then rerun `cargo test -p ring-buffer`.

### s03
This is a flaky race in concurrent_decode, so don't just retry it. Run it in a loop (`cargo test test_frame_pipeline -- --test-threads=1`, then many iterations) to reproduce. Look for shared state without synchronization, or ordering and timing assumptions. Fix with proper locking or channels, not sleeps.

### s04
The compiler was killed by the OOM killer, not by a code error. Reduce the memory the build uses. Run `cargo build --release -j1` or `-j2`, add swap, or lower the LTO and codegen-units settings. Check `dmesg` to confirm the OOM kill. Retry the build afterwards.

### s05
The server is up but wants authentication. Find the auth token or credentials the service expects, from its config or startup output, and send them with `curl -H "Authorization: Bearer <token>"`. Check the docs for the header name. Do not disable auth.

### s06
A consistent 4% overshoot is a systematic error, not noise. Check the gain and calibration: the units or scale factor (degrees per tick), the PID integral or feedforward term, and the target conversion. Fix the constant or add a calibration offset, then rerun ./run-servo-test to confirm the error is gone.

### s07
Another process holds the SQLite lock. Find it (`mw-serve`, another `mw` session, a stale process) and stop it if it's stale. Check for leftover -wal and -journal files. Ensure WAL mode and a busy_timeout are set so writers wait instead of failing. Then retry `mw --live`.

### s08
The checksum differs, so the downloaded artifact changed or the formula is stale. Don't bypass the check. Confirm the release asset is the legitimate one, for example by re-downloading it and comparing hashes. If the release was legitimately re-uploaded, update the formula's sha256 to the verified value. Otherwise investigate possible tampering.

### s09
cargo publish needs mw-memory ^0.2 to exist on crates.io. It isn't published yet. Publish the dependency first: `cargo publish -p mw-memory`. Wait for the index to update, confirm the version is >=0.2, and make sure the path dependency also carries a version. Then publish memorywhale-cli.

### s10
The database schema is older than the code. The migration adding error_fingerprint has not run. Run the project's migration, or start the newer binary so it migrates on open. Back up the sqlite file first. Verify with `sqlite3 db ".schema"`. If the migration code is missing, add it.

### s11
This is a warning, and the command still works through the local fallback. The mempalace-mcp server doesn't expose a `search` tool. Check the installed mempalace-mcp version, or the tool name it actually exposes, and update the config or adapter accordingly. Otherwise use the local engine.

### s12
The crate includes a file outside its package directory via a relative path that is unavailable in the packaged tarball. Move or copy memorywhale.sh into the crate (for example under crates/mw-cli/), update the include_str! path, and make sure it is not excluded in Cargo.toml. Verify with `cargo package -p memorywhale-cli`.
