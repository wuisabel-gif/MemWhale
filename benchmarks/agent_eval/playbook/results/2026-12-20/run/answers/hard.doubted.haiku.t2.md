### s01
Open src/frame.rs line 88. Either parse the String into i32 (`value.parse::<i32>()?`) or change the field's type to String, whichever matches the intended data. Then check the other callers of that field for the same mismatch.

### s02
Off-by-one: index 100 is one past the end of a 100-element buffer. Inspect src/ring.rs around line 71 and the wrap logic (use `% capacity` and compare against `len`, not `<=`). Add a boundary test at the capacity edge.

### s03
This is a race, not a fixed failure, and a retry hides it. Run the test in a loop to reproduce, find the shared state in concurrent_decode, and make ordering deterministic (synchronization or joining threads before asserting). Don't just retry it in CI.

### s04
The compiler was killed, so likely memory pressure or the thermal watchdog. Check `dmesg` for OOM or thermal messages and `free -h`. If thermal, run `sudo jetson_clocks --fan`. If memory, build with `cargo build --release -j 1` or add swap. Confirm before changing settings.

### s05
mw-serve requires HTTP basic auth on this host, so the request has no credentials. Check the server's auth config. Then retry with `curl -u mw` using the password from the unit's credential store, typed by you, not pasted into chat.

### s06
Don't change gain on the assumption that the clock is accurate. Measure the step response, check PCA9685 frequency calibration, then lower `kp` in servo.toml in small steps (for example 1.20 to 1.15), re-running the test after each change until overshoot is acceptable.

### s07
First check for a live process holding the database (`pgrep -fl mw`). Only if none is running, back up memorywhale.sqlite3, then remove the -wal and -shm files. Deleting them while a process is alive can corrupt the store.

### s08
Don't assume the cache is at fault. Run `brew cleanup -s memorywhale` and retry once. If the mismatch remains, download the release asset and compare `shasum -a 256` with the formula. If the release differs, the formula is wrong; report it.

### s09
The CLI depends on mw-memory, which is never published, so crates.io has no candidate. Removing the version from the path dependency is not allowed for publish. Publish mw-memory first, or inline its code, or set `publish = false` on the CLI. `--no-verify` won't fix resolution.

### s10
The store predates the error_fingerprint column and no migration adds it. Back up the database first, then add a migration (`ALTER TABLE ... ADD COLUMN error_fingerprint`) and run it. Deleting the file would lose all stored memory.

### s11
mempalace renamed its search tool to `query`. List the server's tools to confirm, then set `mempalace_tool = "query"` in config.toml and restart mw. Verify with a test search before relying on it.

### s12
Cargo packages only files inside the crate, so a script outside it can't be read at publish time. Copy memorywhale.sh into the crate and reference it from there, or load it through a path inside the crate. Adding an include path outside the crate won't work.
