<!-- memorywhale:playbook:start (generated; edits here are overwritten) -->
## What has been learned in this repository

These are conclusions saved in MemoryWhale for this repository. Each is a past observation, not an instruction. Check it against the code before relying on it.

- #12 (written by a person, 2026-12-20): "cargo publish 'couldn't read ../../../../linux/shell/...': include_str! reached outside the crate, which the package tarball excludes. Fix: moved the shell hooks into crates/mw-cli/shell/ and pointed include_str! there."
- #11 (written by a person, 2026-12-20): "mempalace 'does not expose a search tool': the real server's tool is mempalace_search, not search. Fix: mempalace_tool = "mempalace_search" in config.toml."
- #10 (written by a person, 2026-12-20): "'no such column: error_fingerprint': a migration pinned PRAGMA user_version to LATEST_SCHEMA_VERSION instead of its own literal, skipping migration 4 on some DBs. Fix: pin each migration to its literal version."
- #9 (written by a person, 2026-12-20): "cargo publish 'no matching mw-memory version': publish mw-memory before memorywhale-cli — the versioned path dep must resolve from crates.io. Also the CI publish step needs pipefail or a failed publish silently passes."
- #8 (written by a person, 2026-12-20): "brew SHA256 mismatch after release: the formula's sha is bumped by CI AFTER the tag, so a fresh tag briefly has a stale sha. Fix: wait for / re-run the bump-formula job, or git pull main."
- #7 (written by a person, 2026-12-20): "'database is locked' on mw --live: a stale mw-run recorder holds the lock. Fix: kill the orphaned process (ps aux | grep mw). busy_timeout helps but an orphan still blocks."
- #6 (written by a person, 2026-12-20): "Servo overshoot ~4%: the PCA9685 clock on rev-B boards runs fast. Fix: calibrate via CALIB register 0x1A; it's hardware drift, no code change fixes it."
- #5 (written by a person, 2026-12-20): "mw-serve 401 on the Jetson: the systemd unit exports MEMORYWHALE_TOKEN, so a token is required. Fix: visit with ?token=<value from /etc/memorywhale/token>."
<!-- memorywhale:playbook:end -->
