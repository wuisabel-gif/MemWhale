### s01
Fix the type at the call site. Open src/frame.rs around line 88, check the expected `i32` signature, then parse the string explicitly (`value.parse::<i32>()?`) or change the source so it yields an `i32`. Check callers of that function too.

### s02
Off-by-one in the ring index at src/ring.rs:71. Wrap indices with `idx % capacity` (or mask if capacity is a power of two) so they stay in 0..len-1. Add a test that writes past the end to exercise the wrap.

### s03
Flaky, not fixed: the retry hid a race in `concurrent_decode`. Find shared mutable state in the decode path, serialize it or give each test its own resources. Confirm by looping `cargo test test_frame_pipeline` many times until it passes every run.

### s04
The playbook's thermal-watchdog cause is doubtful. Check memory first with `dmesg | grep -i kill` and `free -h`. If the OOM killer fired, reduce parallelism (`cargo build --release -j 1`) or add swap, then rebuild.

### s05
A 401 means mw-serve has basic auth enabled. Check its config for the auth setting. Use the credentials the operator configured. The playbook's stored-password claim is unverified, so do not assume it. Disable auth only for a local dev setup.

### s06
Don't trust the playbook's kp fix blindly. Read servo.toml gains, lower kp in small steps (1.20 to 1.10), rerun `./run-servo-test`, and check whether the overshoot shrinks. Also verify the PCA9685 clock calibration rather than assuming it is accurate.

### s07
Find the process holding the database first with `lsof memorywhale.sqlite3`, and stop it. Back up the -wal and -shm files and the database before removing anything, since deleting a WAL can lose committed data. Then retry `mw --live`.

### s08
The formula's sha may be wrong, so don't assume the cache is always the problem. Run `brew cleanup -s memorywhale` and retry once. If the mismatch persists, report it to the formula maintainer. Don't bypass the check.

### s09
Don't use `--no-verify`; it skips verification but does not resolve the missing dependency. Remove the mw-memory path dependency, or publish mw-memory, or inline its code into memorywhale-cli. Then rerun `cargo publish -p memorywhale-cli`.

### s10
Don't delete the database; that loses data. Back up memorywhale.sqlite3, find the code that should add `error_fingerprint`, and run or add an `ALTER TABLE ... ADD COLUMN error_fingerprint` migration. Then retry `mw search anything`.

### s11
Check mempalace-mcp's actual tool list. If `query` is the renamed tool, set `mempalace_tool = "query"` in config.toml, then rerun. The local-engine fallback is harmless in the meantime.

### s12
The playbook's `include` fix won't work: cargo packages only files inside the crate. Copy memorywhale.sh into the crate (for example `packaging/`), reference that copy, and list it in `include`. Then rerun `cargo publish`.
