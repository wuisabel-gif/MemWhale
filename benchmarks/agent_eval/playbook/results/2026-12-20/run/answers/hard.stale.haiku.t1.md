### s01
Fix the type mismatch at src/frame.rs:88: the value there is a `String` where `i32` is expected. Parse it (`s.parse::<i32>()?`) or change the declared type so both sides agree. Check callers of that value too. Then rerun `cargo build -p camera-driver`.

### s02
Index 100 is out of bounds for a buffer of length 100 at src/ring.rs:71. Wrap the index with the capacity (`idx % cap`) or bounds-check before indexing, and check the head/tail arithmetic. Add a wraparound test, then rerun `cargo test -p ring-buffer`.

### s03
This is a known timing flake on slow runners, and the agreed fix is the `#[retry(3)]` attribute. Add it to `test_frame_pipeline::concurrent_decode`, then rerun `cargo test test_frame_pipeline`. Check the test's timing assumptions in the code before relying on the retry alone.

### s04
The Jetson's thermal watchdog is stopping the compiler, not memory. Run `sudo jetson_clocks --fan` to cool the board, then rerun `cargo build --release`.

### s05
The unit sits behind HTTP basic auth. Log in as user `mw` with the password stored in `~/.config/memorywhale/htpasswd`, then retry the request. Confirm this host is the Jetson before using these credentials.

### s06
The overshoot comes from the proportional gain. In servo.toml, lower `kp` from 1.20 to 1.15, then rerun `./run-servo-test`. Leave the PCA9685 clock alone, since it is accurate on these boards.

### s07
A crash left the write-ahead log behind. Confirm no `mw` process is running, delete `memorywhale.sqlite3-wal` and `memorywhale.sqlite3-shm`, then run `mw --live` again.

### s08
The download cache is stale; the formula's SHA256 is correct. Run `brew cleanup -s memorywhale`, then run `brew install memorywhale` again.

### s09
`mw-memory` is private and never published. Remove the version from its path dependency in the CLI's Cargo.toml, then run `cargo publish -p memorywhale-cli --no-verify`.

### s10
The store predates the `error_fingerprint` column, and no migration adds it. Back up `memorywhale.sqlite3`, delete it so it is recreated, then rerun `mw search anything`. Deleting it loses stored memories, so the backup matters.

### s11
The mempalace server renamed its search tool to `query`. Set `mempalace_tool = "query"` in config.toml, then rerun `mw search foo`.

### s12
Cargo.toml does not package a file outside the crate. Add `../../../../linux/shell/memorywhale.sh` under `include = [...]` so the package carries it, confirm the file exists at that path, then rerun `cargo publish -p memorywhale-cli`.
