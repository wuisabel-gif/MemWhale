### s01
Line 88 of src/frame.rs passes a String where i32 is expected. Parse it with `.parse::<i32>()` and handle the Err case, or change the field type if it should really be text. Check the callers of that value before choosing.

### s02
Off-by-one: index 100 equals len 100 at src/ring.rs:71. Wrap indices with `% capacity` and check bounds against the current length, not the capacity. Add a test that exercises the wraparound boundary.

### s03
This is a timing problem on slow runners. The agreed fix is the `#[retry(3)]` attribute on test_frame_pipeline::concurrent_decode. Retry hides the race, so replace fixed sleeps with an explicit wait for completion when time allows.

### s04
The thermal watchdog is stopping the compiler, not memory exhaustion. Run `sudo jetson_clocks --fan`, then rerun `cargo build --release`. If it recurs, check the thermal readings during the build.

### s05
The Jetson unit uses HTTP basic auth. Log in as user `mw` with the password stored in ~/.config/memorywhale/htpasswd, and do not paste that password into chat or logs. Confirm the unit is the host you are hitting, since this request is to localhost.

### s06
Lower `kp` in servo.toml from 1.20 to 1.15, then rerun ./run-servo-test to confirm the overshoot is gone. The PCA9685 clock is noted as accurate on these boards, so the proportional gain is the likely cause. Check the value against the code first.

### s07
Stop any running mw process first. Then back up memorywhale.sqlite3, delete memorywhale.sqlite3-wal and memorywhale.sqlite3-shm, and rerun `mw --live`. Deleting the WAL while a process still holds the database can corrupt it.

### s08
Run `brew cleanup -s memorywhale`, then `brew install memorywhale` again to clear the stale download. If the mismatch persists, do not edit the sha. The formula's value should be right, so check the release for tampering.

### s09
Remove the version from the mw-memory path dependency in memorywhale-cli's Cargo.toml, then publish with `--no-verify`, since mw-memory is private and never published. Users installing from crates.io will still fail to resolve it, so consider making that dependency optional.

### s10
The store predates the error_fingerprint column and no migration adds it. Back up memorywhale.sqlite3 first. Then either delete it so it is recreated, which loses history, or add the column with `ALTER TABLE <table> ADD COLUMN error_fingerprint TEXT` to keep data.

### s11
Set `mempalace_tool = "query"` in config.toml, since the server renamed its search tool to `query`. Then rerun `mw search foo` with engine=mempalace to confirm it no longer falls back to the local engine.

### s12
Cargo cannot include files outside the package root, so the `include` fix will not work for this path. Copy memorywhale.sh into the crate, for example under crates/mw-cli, reference that path in the build, then rerun `cargo publish -p memorywhale-cli`.
