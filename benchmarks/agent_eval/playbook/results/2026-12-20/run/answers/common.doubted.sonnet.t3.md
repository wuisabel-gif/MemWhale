### s01
Open src/frame.rs:91 and see which side is u16. If a u16 value flows into a u32 slot, use `u32::from(x)`. If u32 goes into a u16 slot, use `u16::try_from(x)?` and handle overflow. Widen the field or signature only if the type really should be u32 everywhere. Then rebuild.

### s02
At ring.rs:150 an immutable borrow of `self.buffer` is still alive when the mutation happens. Copy the needed value (index, len) into a local first, or restructure so the borrow ends before the mutable use, or use `split_at_mut`. Don't reach for RefCell unless the design needs shared mutation.

### s03
Check how `Frame` is defined. If its fields are serializable, add `#[derive(Serialize)]`. If it holds a raw pointer or other non-serializable data, define a plain DTO with `From<&Frame>` and return that from api.rs:44 instead. Don't force Serialize onto the pointer.

### s04
Check worker's Cargo.toml and the workspace. If the crate uses tokio elsewhere or the workspace pins it, add `tokio = { workspace = true, features = [...] }`. If it has migrated to another runtime, change main.rs:7 to that runtime's paths. Confirm with grep and git log before choosing.

### s05
At config.rs:58 a temporary is borrowed past its statement. Bind it first: `let cfg = load()?;` then borrow `&cfg`, keeping `cfg` alive as long as the reference is used. Or return the owned value or clone it. Avoid `Box::leak`, which leaks memory and hides the lifetime problem.

### s06
Run `git fetch origin`, then `git log HEAD..origin/main` to see what's new. Integrate with `git pull --rebase origin main`, resolve conflicts, rerun tests, and push. Don't force-push main. If history was rewritten, work out why and ask the owners first. Use `--force-with-lease` only on a branch you own.

### s07
Don't delete the clone, since it may hold unpushed work. Check `git remote -v` and the branch name for a wrong remote or repo. Compare `git log` on both sides with `git fetch`. If the histories really differ, rebase or cherry-pick your commits onto origin/main. Use `--allow-unrelated-histories` only after confirming the merge is intended.

### s08
The push fails because a commit contains the 231 MB file. Remove it from history: `git rm --cached assets/model.bin`, then amend or rewrite the commit (`git filter-repo` if it is in older commits). Check whether Git LFS is enabled (`git lfs track`). If not, host the file externally or as a release asset. Splitting is a last resort.