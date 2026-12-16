### s01
Open src/frame.rs line 88 and see what produces the String. Either parse it (`s.parse::<i32>()?`, handling the error) or change the expected type or field to String, whichever matches the intent. Rebuild with `cargo build -p camera-driver`.

### s02
Off-by-one: index 100 on a buffer of length 100. Look at src/ring.rs:71 and wrap the index (`i % len`) or fix the `<=` to `<`. Check the head/tail increment logic. Add a test at the boundary (index == capacity), then rerun `cargo test -p ring-buffer`.

### s03
Passing on retry means a race or timing dependence. Run the test repeatedly (`cargo test test_frame_pipeline -- --test-threads=1`, loop 50x) to see whether it is a real race in concurrent_decode. If it is only a slow runner, add `#[retry(3)]` as the noted team fix, but only after confirming that and adding the retry crate.

### s04
Don't assume the Jetson thermal note applies. Check `dmesg | grep -i -E "oom|killed"` and `free -m` first. If this is a Jetson and it is thermal, run `sudo jetson_clocks --fan` and rebuild. If it is memory, use `cargo build --release -j2` and add swap.

### s05
Port 7071 is mw-serve. If this is the Jetson unit behind basic auth, retry with `curl -u mw http://localhost:7071/`, entering the password from ~/.config/memorywhale/htpasswd (it may be hashed, so ask the owner). If it is a local machine, check what is listening on 7071 instead.

### s06
Consistent ~4% overshoot suggests the proportional gain is too high. In servo.toml lower `kp` from 1.20 to 1.15, rerun ./run-servo-test, and confirm the overshoot drops. Adjust in small steps. Check that servo.toml is the config the test actually loads.

### s07
Another process probably holds the DB. Find it (`ps`, or `lsof` on memorywhale.sqlite3) and exit it, then rerun. Only if no process is running and the lock persists, back up the sqlite3, -wal and -shm files, then remove the -wal and -shm files. Deleting a WAL can lose uncommitted writes.

### s08
Likely a stale download cache. Run `brew cleanup -s memorywhale`, then `brew install memorywhale` again. If the mismatch persists, don't trust the formula blindly: download the release asset, check `shasum -a 256` against the published checksum, and report it if the two differ.

### s09
mw-memory is not published, so the `^0.2` version requirement can't resolve. Check whether the CLI should depend on it. If it is meant to stay private, drop `version` from the path dependency and publish with `--no-verify`. Otherwise publish mw-memory first, then the CLI.

### s10
Do not delete the database; it holds your saved memory. Back it up, then add a migration (`ALTER TABLE ... ADD COLUMN error_fingerprint TEXT`) or run the app's migration step. If no migration exists, add one. Rerun `mw search anything`. Only recreate the file after exporting the data.

### s11
The mempalace server renamed its tool. Set `mempalace_tool = "query"` in config.toml, then rerun `mw search foo`. If it still falls back to the local engine, list the server's tools to confirm the name.

### s12
The `include` list can't pull in files from outside the crate directory. Copy or move memorywhale.sh into the crate (e.g. crates/mw-cli/assets/), update the path that references it, and add it to `include = [...]`. Check with `cargo package --list -p memorywhale-cli`, then publish.
