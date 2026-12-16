### s01
Convert explicitly at src/frame.rs:91, for example `let v = u16::try_from(value).map_err(...)?;`, so overflow is handled rather than silently truncated. If the field should really be 32-bit, change the declared type to u32 and update its users instead.

### s02
Avoid holding the immutable borrow across the mutable use. Copy the needed value (index, length, or small field) into a local before the mutable call at src/ring.rs:150, or split the borrow by destructuring self into separate fields first.

### s03
Add `#[derive(Serialize)]` to the `Frame` struct, with `serde = { version = "1", features = ["derive"] }` in the api crate's Cargo.toml. Also derive or implement Serialize for every nested type inside Frame, or mark those fields `#[serde(skip)]`.

### s04
Add the missing dependency to crates/worker/Cargo.toml under [dependencies], for example `tokio = { version = "1", features = ["full"] }`, or reference a workspace-level tokio entry. Then rerun `cargo build -p worker`.

### s05
The temporary is dropped at the end of the statement while a reference to it is kept. Bind the temporary to a `let` at src/config.rs:58 so it lives long enough, or store an owned value (`.to_string()` / `.to_owned()`) instead of a borrow.

### s06
Someone pushed to origin/main first. Run `git fetch origin`, then `git rebase origin/main` (or merge it), resolve any conflicts, rebuild and test, and push again. Do not force-push to main.

### s07
Check first with `git log --oneline origin/main` and `git log --oneline main` to confirm the remote and local histories really share no commits and that you are using the intended remote. If so, and the remote's history is the one to keep, review the content, then run `git pull --allow-unrelated-histories origin main` and resolve conflicts.

### s08
GitHub rejects files over 100 MB. Either move it to Git LFS (`git lfs install`, `git lfs track "assets/model.bin"`, then `git lfs migrate import --include="assets/model.bin"`), or remove it from history with git filter-repo and add it to .gitignore. Rewriting history needs agreement from the team before any force push.
