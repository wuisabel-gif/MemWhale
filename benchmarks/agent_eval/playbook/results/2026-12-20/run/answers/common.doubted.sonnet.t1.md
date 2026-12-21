### s01
Open frame.rs:91 and see which side is the real source of truth. If the value legitimately fits, convert explicitly with `u16::try_from(x)?` and handle the error. If the sensor/pixel type was genuinely widened, change the field and signatures to u32 consistently. Rebuild.

### s02
Read ring.rs:150 to find the immutable borrow still alive when the mutable one starts. Fix by shortening the borrow: copy the needed value (index/len) into a local first, or split the borrow with `split_at_mut`/ index-based access. Avoid RefCell unless truly needed. Rebuild.

### s03
Don't derive Serialize on Frame blindly. Check Frame's fields: if a raw pointer is there, create a serializable DTO struct (`#[derive(Serialize)]`) with `From<&Frame>`, and return that from api.rs:44. Otherwise derive Serialize and make sure serde is in Cargo.toml.

### s04
Check worker's Cargo.toml and other crates for the async runtime in use. If tokio is the project's runtime, add `tokio = { version = "1", features = ["full"] }` (or rt/macros). If the crate truly uses async-std, switch the main.rs:7 paths. Don't guess; match the workspace.

### s05
The temporary is dropped at end of statement. Bind it first: `let cfg = load().unwrap(); let r = &cfg;` so it lives long enough, or return/own the value instead of a reference. Avoid Box::leak; it leaks memory and hides the ownership problem. Rebuild.

### s06
Don't force-push. Run `git fetch origin`, then `git pull --rebase origin main` (or merge), resolve conflicts, run tests, and push normally. If history was deliberately rewritten (e.g. by a bot), confirm with the team before any `--force-with-lease`.

### s07
Don't delete the clone. Run `git log --oneline -3` and `git remote -v` to confirm you're pulling the right repo/branch. If the repos genuinely share no history and merging is intended, use `git pull --allow-unrelated-histories` after inspecting; otherwise fix the remote or branch name.

### s08
Remove the large file from history (`git rm --cached`, then `git filter-repo` or `git rebase`/`reset --soft` if only recent commits). Store it with Git LFS (`git lfs track`) if enabled, or host it externally (release asset/bucket) and add it to .gitignore. Then push.
