### s01
At src/frame.rs:91 a u32 is assigned where u16 is expected. Prefer narrowing explicitly with `u16::try_from(value)?` (or handle the error) so out-of-range values fail loudly. Only use `as u16` if truncation is known to be safe. Change the field type to u32 if the wider type is the intended one. Then rerun `cargo build -p camera-driver`.

### s02
At src/ring.rs:150 an immutable borrow of self.buffer is still alive when a mutable use happens. Copy the needed values out first (for example `let len = self.buffer.len();` or the element you need), or end the immutable borrow before the mutable call. Use `split_at_mut` if two disjoint slices are needed. Then rerun `cargo build -p ring-buffer`.

### s03
Frame does not implement Serialize, which api.rs:44 requires. Add `#[derive(serde::Serialize)]` to the Frame struct in the frame module, and derive it for any nested types it contains. Make sure serde is a dependency with the derive feature in the crate's Cargo.toml. Alternatively, serialize a dedicated DTO in api.rs. Then rerun `cargo build -p api`.

### s04
The worker crate uses tokio in src/main.rs:7 but does not declare it. Add `tokio = { version = "1", features = ["full"] }` under [dependencies] in worker's Cargo.toml, or use `tokio.workspace = true` if the workspace declares it. Then rerun `cargo build -p worker`.

### s05
At src/config.rs:58 a temporary is dropped while a reference to it is still used. Bind the temporary to a named local variable first, then borrow from that variable. Alternatively, store an owned value such as a String instead of a reference. Then rerun `cargo build -p config-loader`.

### s06
The remote main has commits that the local main lacks. Run `git fetch origin`, then `git pull --rebase origin main` (or merge origin/main), resolve any conflicts, rebuild and test, and run `git push origin main`. Do not force-push to main.

### s07
The local main and origin/main share no common ancestor. Run `git log --oneline origin/main` and `git log --oneline main` to confirm which history is the real one. If both must be combined, run `git pull origin main --allow-unrelated-histories` and resolve conflicts. Do not force-push or reset without confirming with the user.

### s08
assets/model.bin (231.40 MB) exceeds GitHub's 100 MB limit, so the push is rejected. If the file is only in the new commit, remove it with `git rm --cached assets/model.bin`, add it to .gitignore, and amend the commit. If it is already in history, rewrite history with git filter-repo. Or track it with Git LFS (`git lfs track "*.bin"`), re-add it, and push.
