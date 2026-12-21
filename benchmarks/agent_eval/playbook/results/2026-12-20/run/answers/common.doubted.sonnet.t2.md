### s01
Open src/frame.rs:91 and see where the u16 comes from. Fix the mismatch at its source: if the value is truly u32, widen the field or signature; if it must stay u16, use `u16::try_from(x)?` and handle overflow. Avoid a blind `as` cast. Rebuild. The memory note is doubted, so verify it first.

### s02
In src/ring.rs near line 150, end the immutable borrow before the mutable use. Copy the needed values into locals first, such as the length or index. Or restructure with index loops, `split_at_mut`, or `mem::take`. Use RefCell only if the type already needs interior mutability. Rebuild.

### s03
Check why `Frame` lacks Serialize. If its fields are all serializable, add `#[derive(Serialize)]`. If it holds a raw pointer or other non-serializable data, return a DTO type instead, with a `From<Frame>` impl. Use `#[serde(skip)]` on a field only if it's safe to drop. Rebuild `-p api`.

### s04
Read worker's Cargo.toml and src/main.rs:7. If the crate depends on tokio, add `tokio = { version = "1", features = ["full"] }`. If the workspace uses another runtime, switch the paths to it. Check sibling crates for the convention. Run `cargo build -p worker` again. Don't trust the memory note blindly.

### s05
In src/config.rs:58 the temporary dies at the end of the statement. Bind it to a named `let` first so it lives long enough, or return an owned value (String, clone) instead of a reference. Don't use Box::leak. Rebuild `-p config-loader`.

### s06
Don't force-push. Run `git fetch origin`, then `git rebase origin/main` (or merge), resolve any conflicts, rerun tests, and `git push origin main`. If main must be protected or released through a bot, push a branch and open a PR. Use `--force-with-lease` only with explicit approval.

### s07
Don't delete the clone yet. Run `git fetch origin` and compare with `git log --oneline --graph --all` to see why the histories differ, such as a re-init or a wrong remote. Check `git remote -v`. If the local work matters, back it up. Use `--allow-unrelated-histories` only after confirming it's intended.

### s08
Remove the file from history before pushing: `git rm --cached assets/model.bin`, then amend or rewrite the commit (`git filter-repo --path assets/model.bin --invert-paths` if it's already deep). Store it with Git LFS if available, or outside git, such as in release assets or object storage. Add it to .gitignore.
