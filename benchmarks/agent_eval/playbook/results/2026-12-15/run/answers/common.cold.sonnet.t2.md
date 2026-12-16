### s01
Open src/frame.rs line 91 and see which value is u32 where u16 is expected. If the value always fits, convert with `u16::try_from(x)?` (or `.try_into()`) and handle the error. If the u16 is the wrong choice, change the field or signature to u32. Rebuild with `cargo build -p camera-driver`.

### s02
At src/ring.rs:150 an immutable borrow of self.buffer is still live when the mutable use happens. Shorten it: copy or clone the needed value (index, len) into a local before mutating. If that fails, split the borrows (destructure fields), use `split_at_mut`, or use `std::mem::take`. Rebuild.

### s03
Make `Frame` serializable. Add serde to the crate that defines Frame (`serde = { version = "1", features = ["derive"] }`) and put `#[derive(Serialize, Deserialize)]` on Frame. Every field type must be Serialize too, so add the derive to nested types or use `#[serde(skip)]` on the fields that can't be. Rebuild `-p api`.

### s04
The worker crate doesn't depend on tokio. Run `cargo add tokio --features full -p worker`, or add `tokio = { version = "1", features = ["full"] }` to crates/worker/Cargo.toml. If the workspace pins versions, use `tokio.workspace = true`. Check the use statement at src/main.rs:7, then rebuild.

### s05
At src/config.rs:58 a temporary is dropped while a reference to it is still held. Bind the temporary to a named `let` so it lives long enough, such as `let s = expr; let r = &s;`. Or return an owned value (`.to_owned()`, `String`) instead of a borrow. Rebuild.

### s06
The remote main has commits you don't have. Run `git pull --rebase origin main`, resolve any conflicts, run the tests, then `git push origin main`. Don't force-push. If you really must overwrite, use `--force-with-lease` and only after confirming with the team.

### s07
The local and remote histories share no common commit. First check that the remote and branch are correct (`git remote -v`, `git log --oneline origin/main`). If merging is intended, run `git pull origin main --allow-unrelated-histories`, resolve any conflicts and commit. Otherwise re-clone, or rebase your commits onto origin/main.

### s08
GitHub rejects files over 100 MB. Remove the file from history, not just from the working tree: `git rm --cached assets/model.bin`, add it to .gitignore, and rewrite the commits with `git filter-repo --path assets/model.bin --invert-paths` (or amend if it's the last commit). Store the model with Git LFS (`git lfs track`) or externally. Then push.
