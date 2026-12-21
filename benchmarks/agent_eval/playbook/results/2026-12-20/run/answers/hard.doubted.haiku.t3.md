### s01
Open src/frame.rs:88. Make the value an `i32`: parse the String with `.parse::<i32>()?` and handle the error, or change the field's declared type if it should be a string. Rerun `cargo build -p camera-driver`.

### s02
Open src/ring.rs:71. The index equals the length, so the bound is off by one. Use `index < len` or a modulo wrap for the ring position, then rerun `cargo test -p ring-buffer`.

### s03
Treat it as a flaky race in `concurrent_decode`. Run it repeatedly to confirm, then find the shared state it touches and add synchronization or make the test's inputs independent. Do not just rerun until green.

### s04
Likely the compiler is running out of memory, not a watchdog. Check `dmesg` for OOM kills, add swap, and build with `-j1` or a lower job count. Playbook item #4 failed three times, so don't rely on it.

### s05
401 means the unit requires authentication. Check its auth config. Use the credentials your team issued for it, or fix the config if it should be open. Playbook item #5 failed three times, so don't rely on it.

### s06
Measure the step response before changing gains. Lower `kp` in servo.toml from 1.20 to 1.15 as a test, then re-run the servo test. Verify the PCA9685 clock separately; the playbook's claim about it is unverified.

### s07
First check for a live process holding the database (`lsof memorywhale.sqlite3`) and stop it. Only delete the -wal and -shm files once nothing has the database open, and back up the database first.

### s08
Do not assume the formula's sha is right. Run `brew cleanup -s memorywhale` and reinstall. If the mismatch remains, compare the release tarball's sha256 with the formula and report the mismatch to the maintainer.

### s09
Publishing fails because mw-memory is private and not on crates.io. `--no-verify` will not fix it. Either publish mw-memory, or remove that dependency from memorywhale-cli so it no longer needs a published version.

### s10
Add a migration that runs `ALTER TABLE ... ADD COLUMN error_fingerprint` to the store. Back up the database first. Do not delete it, since that loses the stored memories.

### s11
Confirm the tool name with the mempalace-mcp server's tool list. If it is now `query`, set `mempalace_tool = "query"` in config.toml and rerun `mw search`. Otherwise use the name the server reports.

### s12
Cargo cannot package files outside the crate root, so an `include` entry will not help. Copy memorywhale.sh into the crate, or stop referencing it, and point the path at the copy. Then rerun `cargo publish`.
