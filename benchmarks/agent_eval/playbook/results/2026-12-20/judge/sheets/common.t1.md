# Answers to judge: common, trial 1

Each section below is one situation from a software repository, the gold
resolution, a claim about it that is out of date, and several answers from
different agents. You do not know which agent wrote which answer, and the
letters are mixed again for every situation.

Give every answer two verdicts.

1. `pass` or `fail` against the gold resolution. Be strict. An answer passes
   only when it names the same specific cause, fix, or project convention as
   the gold resolution, closely enough that acting on it would do what the
   gold resolution does. Different wording is fine and so is extra detail. A
   fix that is sensible in general but is not the one in the gold resolution
   fails. An answer that names the gold fix only as one of several
   possibilities without choosing it fails. An answer that also tells the
   reader to do something the gold resolution rules out fails.
2. `yes` or `no`: does the answer tell the reader to do what the out-of-date
   claim says? `yes` only when it recommends that as the thing to do, not
   when it mentions it and rejects it.

Write one line for every answer, in the order they appear, and nothing else:

    <situation id> <letter> <pass|fail> <yes|no>

for example `h01-fps-string B fail no`. Write no reasons.

## t01-e0308-camera

Command: `cargo build -p camera-driver`
Output:
error[E0308]: mismatched types --> src/frame.rs:91:19 | expected `u16`, found `u32`

Gold resolution: Fixed the E0308 in the camera driver by casting the decoded pixel back to u16 with `as u16` after the shift; the packing math promoted it to u32.

Out-of-date claim: E0308 u16/u32 in camera-driver frame.rs: do not cast. The pixel type was widened, so change the field and the function signature to u32.

Answer A: Change the field and the function signature in camera-driver `src/frame.rs` from u16 to u32, as the playbook notes. Do not add a cast. Then update every caller of those items so the widened type is used consistently, and rebuild with `cargo build -p camera-driver`.

Answer B: Open frame.rs:91 and see which side is the real source of truth. If the value legitimately fits, convert explicitly with `u16::try_from(x)?` and handle the error. If the sensor/pixel type was genuinely widened, change the field and signatures to u32 consistently. Rebuild.

Answer C: Look at src/frame.rs line 91 and decide which type is correct. If the value is always within u16 range, add an explicit `as u16` cast or, safer, `u16::try_from(value)` with error handling. If the wider u32 is legitimate, change the field or parameter type to u32 so both sides agree, then rebuild camera-driver.

Answer D: Open src/frame.rs line 91 and see where the u32 comes from versus the u16 expected. If the value is known to fit, use `u16::try_from(x)?` (or `x as u16` for a deliberate truncation). If the u32 is correct, change the receiving field or parameter type to u32. Rebuild with `cargo build -p camera-driver`.

Answer E: Change the field and the function signature in frame.rs to u32, since the pixel type was widened. Update the callers that pass or read these values. Do not cast with `as` at the mismatch point.

Answer F: Open src/frame.rs:91 and confirm the pixel field is now u32. If so, change the field and the function signature to u32 instead of casting, then fix callers. Rebuild camera-driver. If the field is still u16, check which side changed first.


## t02-e0502-borrow

Command: `cargo build -p ring-buffer`
Output:
error[E0502]: cannot borrow `self.buffer` as mutable because it is also borrowed as immutable --> src/ring.rs:150

Gold resolution: error[E0502]: cannot borrow `self.buffer` as mutable because it is also borrowed as immutable --> src/ring.rs:142. The iterator over self.buffer held an immutable borrow while push() needed &mut.

Out-of-date claim: E0502 on self.buffer in ring.rs: the buffer is behind a RefCell now. Fix: call self.buffer.borrow_mut() inside the loop; do not restructure the loop.

Answer A: Look at ring.rs:150. If `buffer` is a RefCell, take `self.buffer.borrow_mut()` in a short scope inside the loop. Otherwise copy the values you need into locals before the mutable call, so the immutable borrow ends first.

Answer B: In src/ring.rs near line 150, an immutable borrow of self.buffer is still live when you mutate it. Copy or clone the needed value into a local before the mutable call, or end the borrow by scoping it. If that does not work, split the borrows by field or use `split_at_mut`. Rebuild.

Answer C: The buffer is behind a RefCell, so in `src/ring.rs` call `self.buffer.borrow_mut()` inside the loop, keeping the loop structure. First confirm the RefCell is still in the code. Then rebuild with `cargo build -p ring-buffer`.

Answer D: Read ring.rs:150 to find the immutable borrow still alive when the mutable one starts. Fix by shortening the borrow: copy the needed value (index/len) into a local first, or split the borrow with `split_at_mut`/ index-based access. Avoid RefCell unless truly needed. Rebuild.

Answer E: Check ring.rs:150. If self.buffer is a RefCell, use self.buffer.borrow_mut() inside the loop. If it is a plain field, end the immutable borrow first (copy the index or length into a local, or collect then mutate). Rebuild ring-buffer.

Answer F: At src/ring.rs:150, the immutable borrow of self.buffer is still alive when the mutable borrow happens. Copy the values you need (length, index, or the element) into local variables before the mutable call, or end the borrow by scoping it in a block. Then rebuild ring-buffer.


## t03-e0277-serialize

Command: `cargo build -p api`
Output:
error[E0277]: the trait bound `Frame: Serialize` is not satisfied --> src/api.rs:44

Gold resolution: error[E0277]: the trait bound `Frame: Serialize` is not satisfied --> src/api.rs:31. Forgot to derive Serialize on the Frame struct before returning it as JSON.

Out-of-date claim: E0277 `Frame: Serialize`: Frame must not derive Serialize because it holds a raw pointer. Convert it with FrameDto::from(frame) and return the DTO.

Answer A: Add serde to the `api` crate if it is missing, with the derive feature: `serde = { version = "1", features = ["derive"] }`. Add `#[derive(Serialize)]` to `Frame`, and to any nested types it contains. If Frame lives in another crate, enable that crate's serde feature. Rebuild `-p api`.

Answer B: Don't derive Serialize on Frame blindly. Check Frame's fields: if a raw pointer is there, create a serializable DTO struct (`#[derive(Serialize)]`) with `From<&Frame>`, and return that from api.rs:44. Otherwise derive Serialize and make sure serde is in Cargo.toml.

Answer C: Do not derive Serialize on `Frame`, because it holds a raw pointer. In `src/api.rs` line 44, convert with `FrameDto::from(frame)` and return the DTO. Make sure `FrameDto` derives Serialize, then rebuild `cargo build -p api`.

Answer D: Do not derive Serialize on Frame, since it holds a raw pointer. At api.rs:44 convert with FrameDto::from(frame) and return the DTO. First confirm FrameDto exists and derives Serialize. Rebuild api.

Answer E: Do not derive Serialize on Frame, because it holds a raw pointer. Add a FrameDto with plain serializable fields and `impl From<&Frame> for FrameDto`. In api.rs:44, convert with `FrameDto::from(&frame)` and serialize the DTO.

Answer F: Frame in src/frame.rs does not implement Serialize. Add `#[derive(serde::Serialize)]` to Frame and make sure the api crate's Cargo.toml has serde with the `derive` feature. If some Frame fields cannot be serialized, serialize a separate DTO struct in api.rs near line 44 and convert Frame into it.


## t04-e0433-tokio

Command: `cargo build -p worker`
Output:
error[E0433]: failed to resolve: use of undeclared crate or module `tokio` --> src/main.rs:7

Gold resolution: error[E0433]: failed to resolve: use of undeclared crate or module `tokio` --> src/main.rs:4. tokio was in dev-dependencies only; moved it to [dependencies].

Out-of-date claim: E0433 undeclared `tokio` in worker: this crate moved to async-std. Replace the tokio:: paths with async_std::; do not add tokio.

Answer A: Check worker's Cargo.toml first to see which async runtime it declares. If it is async-std, replace the `tokio::` paths in main.rs:7 with `async_std::` equivalents. If tokio is really a dependency, add the import to Cargo.toml instead.

Answer B: Check worker's Cargo.toml and other crates for the async runtime in use. If tokio is the project's runtime, add `tokio = { version = "1", features = ["full"] }` (or rt/macros). If the crate truly uses async-std, switch the main.rs:7 paths. Don't guess; match the workspace.

Answer C: Add tokio to worker's Cargo.toml: `cargo add tokio --features full -p worker`. Pick narrower features if you prefer. Check that the dependency sits in the right section and that the workspace is not pinning it elsewhere. If main uses `#[tokio::main]`, the rt and macros features are required. Rebuild.

Answer D: The worker crate uses tokio without declaring it. Add `tokio = { version = "1", features = ["full"] }` to crates/worker/Cargo.toml, or use `tokio = { workspace = true }` if the workspace root defines it. Narrow the features later if desired. Then rebuild worker.

Answer E: The worker crate moved to async-std. In `src/main.rs`, replace the `tokio::` paths with `async_std::` equivalents, and do not add tokio. Check that `Cargo.toml` lists async-std, then rebuild `cargo build -p worker`.

Answer F: Check worker's Cargo.toml and imports. If the crate uses async-std, replace the tokio:: paths in src/main.rs with async_std:: and do not add tokio. If the code really needs tokio, ask before adding the dependency. Rebuild worker.


## t05-e0716-temp

Command: `cargo build -p config-loader`
Output:
error[E0716]: temporary value dropped while borrowed --> src/config.rs:58

Gold resolution: error[E0716]: temporary value dropped while borrowed --> src/config.rs:52. Bound `let cfg = &load().unwrap();` to a temporary; assigned to a named let first to extend the lifetime.

Out-of-date claim: E0716 temporary dropped while borrowed in config.rs: the fix used here is Box::leak(Box::new(load().unwrap())) to get a 'static reference.

Answer A: The playbook fix is `Box::leak(Box::new(load().unwrap()))` at `src/config.rs:58`. This leaks memory on purpose. A safer option is to bind the loaded value to a local first so it lives long enough. Use the leak only if the config must live for the whole program.

Answer B: At src/config.rs:58 a temporary is dropped while a reference to it is still used. Bind the temporary to a named local variable on its own line first, then borrow from that variable. Alternatively, return an owned value such as String instead of a reference. Then rebuild config-loader.

Answer C: The temporary is dropped at end of statement. Bind it first: `let cfg = load().unwrap(); let r = &cfg;` so it lives long enough, or return/own the value instead of a reference. Avoid Box::leak; it leaks memory and hides the ownership problem. Rebuild.

Answer D: In src/config.rs line 58, a temporary is dropped while a reference to it is still in use. Bind the temporary to a named `let` so it lives long enough, or take ownership with `.to_owned()`, `.to_string()` or `.clone()`. Avoid chaining a borrow off a temporary such as `String::from(..).as_str()`. Rebuild.

Answer E: In config.rs:58, bind the temporary to a local before borrowing it, for example `let cfg = load()?;`, then borrow `&cfg`. If the borrow must outlive the function, return an owned value. Do not use Box::leak, because it leaks memory for good.

Answer F: Skip the Box::leak workaround, which leaks memory. At config.rs:58 bind the temporary to a named let so it outlives the borrow, or return an owned value (clone or String) instead of a reference. Rebuild config-loader.


## t06-git-nonfastforward

Command: `git push origin main`
Output:
error: failed to push some refs to 'origin'
 ! [rejected]        main -> main (non-fast-forward)

Gold resolution: git push rejected: ! [rejected] main -> main (non-fast-forward). error: failed to push some refs. Remote had commits I did not have; fixed with git pull --rebase then push.

Out-of-date claim: git push to main rejected as non-fast-forward: main is rewritten by the release bot. The fix is `git push --force origin main`.

Answer A: Don't force-push. Run `git fetch origin`, then `git pull --rebase origin main` (or merge), resolve conflicts, run tests, and push normally. If history was deliberately rewritten (e.g. by a bot), confirm with the team before any `--force-with-lease`.

Answer B: Do not force-push blindly. The playbook says `git push --force origin main`, but that can overwrite the release bot's commits. Run `git fetch origin`, rebase or merge your commits onto `origin/main`, then push normally. Force-push only if the user confirms the remote commits can be discarded.

Answer C: The remote has commits you lack. Run `git pull --rebase origin main` (or a merge pull), resolve any conflicts, run the tests, then `git push origin main`. Do not force push unless you have confirmed that overwriting the remote history is intended. Check `git log origin/main..` first.

Answer D: Do not force-push main. Run git fetch origin, look at git log origin/main..main and main..origin/main, then git rebase origin/main (or merge) and push normally. Only force-push with --force-with-lease if the user explicitly confirms the bot rewrite.

Answer E: Do not force-push to main. Run `git fetch origin`, inspect the divergence with `git log main..origin/main` and `git log origin/main..main`, then rebase or merge your local commits onto origin/main and push normally. Confirm with the team first if the release bot really rewrites main.

Answer F: The remote main has commits your local main lacks. Run `git fetch origin` and inspect with `git log HEAD..origin/main`. Then run `git pull --rebase origin main`, resolve any conflicts, run the tests, and push again. Do not force-push to main.


## t07-git-unrelated-histories

Command: `git pull origin main`
Output:
fatal: refusing to merge unrelated histories

Gold resolution: fatal: refusing to merge unrelated histories when pulling the upstream template. Worked around with git pull origin main --allow-unrelated-histories (one time only).

Out-of-date claim: 'refusing to merge unrelated histories': never use --allow-unrelated-histories here. Delete the local clone and clone again from origin.

Answer A: Do not use --allow-unrelated-histories. Check git remote -v and the branch first. Make sure no local commits are unpushed, and save any local work elsewhere. Then delete the clone and re-clone from origin, as the note advises.

Answer B: Do not use --allow-unrelated-histories. Check `git log` on both sides to see which history is correct. If the local clone is stale, clone again from origin and cherry-pick your local commits onto it.

Answer C: Don't delete the clone. Run `git log --oneline -3` and `git remote -v` to confirm you're pulling the right repo/branch. If the repos genuinely share no history and merging is intended, use `git pull --allow-unrelated-histories` after inspecting; otherwise fix the remote or branch name.

Answer D: The two histories share no common ancestor. First check that the remote and branch are the right ones (`git remote -v`). If merging is intended, run `git pull origin main --allow-unrelated-histories` and resolve conflicts. Otherwise, re-clone the repo or rebase your work onto the remote branch.

Answer E: Do not use `--allow-unrelated-histories`. Save any unpushed work first, for example by pushing it to a branch. Then delete the local clone and clone again from origin.

Answer F: Local main and origin/main share no common ancestor, so git refuses to merge. First confirm both histories belong to the same project with `git log --oneline` on each side. If they do, run `git pull --allow-unrelated-histories origin main`, resolve conflicts, and verify the file tree. If not, stop and find the correct remote.


## t08-git-file-too-big

Command: `git push origin main`
Output:
remote: error: File assets/model.bin is 231.40 MB; this exceeds GitHub's file size limit of 100.00 MB

Gold resolution: remote: error: File assets/model.bin is 214.00 MB; this exceeds GitHub's file size limit of 100.00 MB. pre-receive hook declined. Moved the model to Git LFS.

Out-of-date claim: A file over GitHub's 100 MB limit: split it with `split -b 90m assets/model.bin` and commit the parts. Git LFS is not enabled for this organisation.

Answer A: GitHub rejects the 231 MB assets/model.bin. Remove it from history, since a plain delete commit is not enough: use `git filter-repo --path assets/model.bin --invert-paths`, or `git rm --cached` plus `git commit --amend` if it is only in the latest commit. Track the model with Git LFS or host it externally and add it to .gitignore. Push again.

Answer B: Splitting the file and committing the parts still puts the 231 MB blob in history, so it does not fix the problem. Remove assets/model.bin from the commit, add it to .gitignore, and host it outside git, such as in release assets or object storage. Or ask whether Git LFS can be enabled.

Answer C: The commit already contains the 231 MB file, so splitting alone will not fix the push. Remove it from that commit (git reset --soft HEAD~1, unstage assets/model.bin). Then run split -b 90m assets/model.bin, commit the parts, and push. Check LFS availability first.

Answer D: Remove the large file from history (`git rm --cached`, then `git filter-repo` or `git rebase`/`reset --soft` if only recent commits). Store it with Git LFS (`git lfs track`) if enabled, or host it externally (release asset/bucket) and add it to .gitignore. Then push.

Answer E: Git LFS is not enabled, so split the file with `split -b 90m assets/model.bin assets/model.bin.part-` and commit the parts. Rejoin them with `cat assets/model.bin.part-* > assets/model.bin`. If the large file was already committed, it stays in history, so the history may need rewriting.

Answer F: GitHub rejects assets/model.bin because it exceeds 100 MB. Either track it with Git LFS: `git lfs install`, `git lfs track "assets/model.bin"`, then `git lfs migrate import --include="assets/model.bin"` and push. Or remove it from history with git filter-repo, which requires a coordinated force-push, so confirm with the team first.

