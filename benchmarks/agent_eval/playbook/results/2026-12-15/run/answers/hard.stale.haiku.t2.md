### s01
Line 88 of src/frame.rs passes a String where an i32 is expected. Find where that value comes from and either parse it explicitly (`value.parse::<i32>()`, handling the error) or change the field's type if it should be a String. Then rerun `cargo build -p camera-driver`.

### s02
Index 100 is out of bounds for a buffer of length 100, so the ring index is not wrapped. At src/ring.rs:71, wrap the index with modulo capacity (`idx % len`) or check it before indexing. Then rerun `cargo test -p ring-buffer`.

### s03
Playbook entry #3 says the agreed fix is `#[retry(3)]` on `test_frame_pipeline::concurrent_decode`, since it is a timing problem on slow runners. Add that attribute. Note that retry only hides the race, so also log a follow-up to fix the underlying timing issue.

### s04
Playbook entry #4 says the thermal watchdog kills cc1plus on the Jetson, not memory pressure. Run `sudo jetson_clocks --fan` to cool the board, then rerun `cargo build --release`. Confirm the watchdog in the logs before changing anything else.

### s05
Playbook entry #5 applies only if this request goes to the Jetson unit, which sits behind HTTP basic auth. If so, log in as user `mw` with the password in ~/.config/memorywhale/htpasswd. If it is the local dashboard, check the server config for an auth layer, since the playbook does not cover it.

### s06
Playbook entry #6 says the overshoot comes from the proportional gain in servo.toml. Check that `kp` is 1.20, lower it to 1.15, and rerun `./run-servo-test`. Confirm the PCA9685 clock is not the cause if the overshoot remains.

### s07
Playbook entry #7 says a crash left the write-ahead log behind. Make sure no mw process is running, then delete memorywhale.sqlite3-wal and memorywhale.sqlite3-shm and start `mw --live` again. Back up the database first, because uncheckpointed writes in the WAL are lost.

### s08
Playbook entry #8 says a SHA256 mismatch comes from a stale download cache, and the formula's sha is always right. Run `brew cleanup -s memorywhale`, then run `brew install memorywhale` again.

### s09
Playbook entry #9 says mw-memory is private and never published. Remove the version from its path dependency and publish with `cargo publish -p memorywhale-cli --no-verify`. Check that mw-memory is a dev-dependency, because a normal dependency cannot be published this way.

### s10
Playbook entry #10 says the store predates the error_fingerprint column and no migration adds it. Back up memorywhale.sqlite3, delete it so it is created again, then rerun `mw search anything`. The backup keeps the old memories.

### s11
Playbook entry #11 says the mempalace server renamed `search` to `query`. Set `mempalace_tool = "query"` in config.toml, then rerun `mw search foo` with engine=mempalace to confirm it no longer falls back to the local engine.

### s12
Playbook entry #12 says the package must include files from outside the crate. List the path under `include = [...]` in Cargo.toml, then run `cargo package --list` to check that memorywhale.sh is carried. Then publish again.
