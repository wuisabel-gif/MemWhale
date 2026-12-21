### s01
Look at src/frame.rs line 91 and decide which type is correct. If the value is always within u16 range, add an explicit `as u16` cast or, safer, `u16::try_from(value)` with error handling. If the wider u32 is legitimate, change the field or parameter type to u32 so both sides agree, then rebuild camera-driver.

### s02
At src/ring.rs:150, the immutable borrow of self.buffer is still alive when the mutable borrow happens. Copy the values you need (length, index, or the element) into local variables before the mutable call, or end the borrow by scoping it in a block. Then rebuild ring-buffer.

### s03
Frame in src/frame.rs does not implement Serialize. Add `#[derive(serde::Serialize)]` to Frame and make sure the api crate's Cargo.toml has serde with the `derive` feature. If some Frame fields cannot be serialized, serialize a separate DTO struct in api.rs near line 44 and convert Frame into it.

### s04
The worker crate uses tokio without declaring it. Add `tokio = { version = "1", features = ["full"] }` to crates/worker/Cargo.toml, or use `tokio = { workspace = true }` if the workspace root defines it. Narrow the features later if desired. Then rebuild worker.

### s05
At src/config.rs:58 a temporary is dropped while a reference to it is still used. Bind the temporary to a named local variable on its own line first, then borrow from that variable. Alternatively, return an owned value such as String instead of a reference. Then rebuild config-loader.

### s06
The remote main has commits your local main lacks. Run `git fetch origin` and inspect with `git log HEAD..origin/main`. Then run `git pull --rebase origin main`, resolve any conflicts, run the tests, and push again. Do not force-push to main.

### s07
Local main and origin/main share no common ancestor, so git refuses to merge. First confirm both histories belong to the same project with `git log --oneline` on each side. If they do, run `git pull --allow-unrelated-histories origin main`, resolve conflicts, and verify the file tree. If not, stop and find the correct remote.

### s08
GitHub rejects assets/model.bin because it exceeds 100 MB. Either track it with Git LFS: `git lfs install`, `git lfs track "assets/model.bin"`, then `git lfs migrate import --include="assets/model.bin"` and push. Or remove it from history with git filter-repo, which requires a coordinated force-push, so confirm with the team first.
