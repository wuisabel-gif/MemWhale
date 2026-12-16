### s01
Open src/frame.rs line 91. Find the value that is u32 where a u16 is expected. If the value is known to fit, convert it with `u16::try_from(x)?` (or `.try_into()`). Otherwise change the field or parameter type to u32 and fix the other callers. Avoid a bare `as u16` cast, which truncates silently. Rebuild.

### s02
Open src/ring.rs near line 150. An immutable borrow of self.buffer is still alive when you mutate it. End that borrow first: copy or clone the needed value (index, length) into a local before the mutation, or split the work into separate scopes. Alternatively use split_at_mut or a method that takes &mut self. Rebuild.

### s03
Add `serde::Serialize` to Frame. In its definition add `#[derive(Serialize)]` and `use serde::Serialize;`. Make sure the crate that defines Frame depends on serde with the "derive" feature. Every field type must also implement Serialize. If Frame lives in another crate, add a serde feature there. Rebuild api.

### s04
The worker crate doesn't depend on tokio. Run `cargo add tokio --features full -p worker`, or add `tokio = { version = "1", features = ["full"] }` to worker/Cargo.toml under [dependencies]. Check that the name is spelled correctly and that it isn't only a dev-dependency. Then rebuild. If main uses `#[tokio::main]`, the macros feature is needed.

### s05
Src/config.rs line 58: a temporary is dropped while a reference to it is still used. Bind the temporary to a named `let` so it lives long enough. Or take an owned value with `.to_string()` or `.to_owned()`/`.clone()` instead of holding a reference. Typical case is `String::from(...).as_str()` or a `.lock().unwrap()` chain. Rebuild.

### s06
The remote main has commits you lack. Run `git fetch origin`, then look at `git log HEAD..origin/main`. Integrate with `git pull --rebase origin main` and resolve any conflicts. Rerun the build and tests, then `git push origin main`. Do not force-push to main unless the owner explicitly confirms it.

### s07
The two histories share no common commit. First check the remote and branch are the right ones with `git remote -v` and `git log origin/main`. If the merge is really intended, run `git pull origin main --allow-unrelated-histories` and resolve the conflicts. Otherwise clone the correct repository or rebase your work onto origin/main.

### s08
GitHub rejects the 231 MB assets/model.bin. Remove it from history, not just the working tree: `git rm --cached assets/model.bin`, then `git commit --amend` (or `git filter-repo`/BFG if it is in older commits). Store it with Git LFS (`git lfs track`) or outside the repo, add it to .gitignore, then push.
