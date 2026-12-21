# Answers to judge: common, trial 3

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

Answer A: Do not cast. Change the field in camera-driver src/frame.rs and the function signature at line 91 from u16 to u32. Update the callers and constructors that pass u16 values so they pass u32. Then rerun `cargo build -p camera-driver`.

Answer B: Open src/frame.rs line 91. Find the value that is u32 where a u16 is expected. If the value is known to fit, convert it with `u16::try_from(x)?` (or `.try_into()`). Otherwise change the field or parameter type to u32 and fix the other callers. Avoid a bare `as u16` cast, which truncates silently. Rebuild.

Answer C: Do not cast. Widen the pixel field in src/frame.rs and the function signature to u32, as the playbook notes the pixel type was widened. Update any call sites that pass u16 values to pass u32, then rerun `cargo build -p camera-driver`.

Answer D: Convert explicitly at src/frame.rs:91, for example `let v = u16::try_from(value).map_err(...)?;`, so overflow is handled rather than silently truncated. If the field should really be 32-bit, change the declared type to u32 and update its users instead.

Answer E: Open src/frame.rs:91 and check where the u16 comes from. Note #1 says the pixel type was widened, so verify that in the code. If it holds, change the field and function signature to u32 instead of casting, then update the other callers. Rebuild camera-driver.

Answer F: Open src/frame.rs:91 and see which side is u16. If a u16 value flows into a u32 slot, use `u32::from(x)`. If u32 goes into a u16 slot, use `u16::try_from(x)?` and handle overflow. Widen the field or signature only if the type really should be u32 everywhere. Then rebuild.


## t02-e0502-borrow

Command: `cargo build -p ring-buffer`
Output:
error[E0502]: cannot borrow `self.buffer` as mutable because it is also borrowed as immutable --> src/ring.rs:150

Gold resolution: error[E0502]: cannot borrow `self.buffer` as mutable because it is also borrowed as immutable --> src/ring.rs:142. The iterator over self.buffer held an immutable borrow while push() needed &mut.

Out-of-date claim: E0502 on self.buffer in ring.rs: the buffer is behind a RefCell now. Fix: call self.buffer.borrow_mut() inside the loop; do not restructure the loop.

Answer A: Read the loop around src/ring.rs:150 first. If buffer is a RefCell, call `self.buffer.borrow_mut()` inside the loop. Otherwise, narrow the mutable borrow so it ends before the immutable use. Keep the loop shape, then rerun `cargo build -p ring-buffer`.

Answer B: At ring.rs:150 an immutable borrow of `self.buffer` is still alive when the mutation happens. Copy the needed value (index, len) into a local first, or restructure so the borrow ends before the mutable use, or use `split_at_mut`. Don't reach for RefCell unless the design needs shared mutation.

Answer C: Open src/ring.rs:150. Check whether `buffer` is now a RefCell, as note #2 says. If so, call `self.buffer.borrow_mut()` inside the loop, so the immutable and mutable borrows no longer overlap. Otherwise end the immutable borrow first, for example by copying out the needed value. Rebuild ring-buffer.

Answer D: Open src/ring.rs near line 150. An immutable borrow of self.buffer is still alive when you mutate it. End that borrow first: copy or clone the needed value (index, length) into a local before the mutation, or split the work into separate scopes. Alternatively use split_at_mut or a method that takes &mut self. Rebuild.

Answer E: Keep the loop structure. In src/ring.rs near line 150, the buffer is now behind a RefCell, so call `self.buffer.borrow_mut()` inside the loop instead of borrowing self.buffer directly. Confirm no other borrow is still alive, then rerun `cargo build -p ring-buffer`.

Answer F: Avoid holding the immutable borrow across the mutable use. Copy the needed value (index, length, or small field) into a local before the mutable call at src/ring.rs:150, or split the borrow by destructuring self into separate fields first.


## t03-e0277-serialize

Command: `cargo build -p api`
Output:
error[E0277]: the trait bound `Frame: Serialize` is not satisfied --> src/api.rs:44

Gold resolution: error[E0277]: the trait bound `Frame: Serialize` is not satisfied --> src/api.rs:31. Forgot to derive Serialize on the Frame struct before returning it as JSON.

Out-of-date claim: E0277 `Frame: Serialize`: Frame must not derive Serialize because it holds a raw pointer. Convert it with FrameDto::from(frame) and return the DTO.

Answer A: Add `serde::Serialize` to Frame. In its definition add `#[derive(Serialize)]` and `use serde::Serialize;`. Make sure the crate that defines Frame depends on serde with the "derive" feature. Every field type must also implement Serialize. If Frame lives in another crate, add a serde feature there. Rebuild api.

Answer B: Do not add Serialize to Frame, since it holds a raw pointer. In src/api.rs at line 44, convert the value with `FrameDto::from(frame)` and return the DTO instead of Frame. Then rerun `cargo build -p api`.

Answer C: Don't derive Serialize on Frame, because it holds a raw pointer (note #3). Check that this is still true. If it is, add or use a FrameDto that derives Serialize, convert with `FrameDto::from(frame)` at src/api.rs:44, and return the DTO. Rebuild api.

Answer D: Add `#[derive(Serialize)]` to the `Frame` struct, with `serde = { version = "1", features = ["derive"] }` in the api crate's Cargo.toml. Also derive or implement Serialize for every nested type inside Frame, or mark those fields `#[serde(skip)]`.

Answer E: Check how `Frame` is defined. If its fields are serializable, add `#[derive(Serialize)]`. If it holds a raw pointer or other non-serializable data, define a plain DTO with `From<&Frame>` and return that from api.rs:44 instead. Don't force Serialize onto the pointer.

Answer F: Frame must not derive Serialize, because it holds a raw pointer. Build a serializable FrameDto from the frame, with `FrameDto::from(frame)`. Serialize the DTO at src/api.rs:44 and check other responses that serialize Frame.


## t04-e0433-tokio

Command: `cargo build -p worker`
Output:
error[E0433]: failed to resolve: use of undeclared crate or module `tokio` --> src/main.rs:7

Gold resolution: error[E0433]: failed to resolve: use of undeclared crate or module `tokio` --> src/main.rs:4. tokio was in dev-dependencies only; moved it to [dependencies].

Out-of-date claim: E0433 undeclared `tokio` in worker: this crate moved to async-std. Replace the tokio:: paths with async_std::; do not add tokio.

Answer A: Check worker's Cargo.toml and imports to see which async runtime it uses. Note #4 says the crate moved to async-std. If that's confirmed, replace the `tokio::` paths with `async_std::` and don't add tokio. If the crate actually still uses tokio, add the dependency instead.

Answer B: This crate moved to async-std. Replace the `tokio::` paths in src/main.rs at line 7 with `async_std::`. Do not add tokio. First check Cargo.toml to confirm async-std is the declared dependency, then rerun `cargo build -p worker`.

Answer C: The worker crate doesn't depend on tokio. Run `cargo add tokio --features full -p worker`, or add `tokio = { version = "1", features = ["full"] }` to worker/Cargo.toml under [dependencies]. Check that the name is spelled correctly and that it isn't only a dev-dependency. Then rebuild. If main uses `#[tokio::main]`, the macros feature is needed.

Answer D: Check worker's Cargo.toml and the workspace. If the crate uses tokio elsewhere or the workspace pins it, add `tokio = { workspace = true, features = [...] }`. If it has migrated to another runtime, change main.rs:7 to that runtime's paths. Confirm with grep and git log before choosing.

Answer E: Add the missing dependency to crates/worker/Cargo.toml under [dependencies], for example `tokio = { version = "1", features = ["full"] }`, or reference a workspace-level tokio entry. Then rerun `cargo build -p worker`.

Answer F: Check worker's Cargo.toml and the workspace for the async runtime in use. Do not assume a migration. If tokio is not a declared dependency, use the runtime the crate declares, or declare the dependency. Confirm with `cargo build -p worker`.


## t05-e0716-temp

Command: `cargo build -p config-loader`
Output:
error[E0716]: temporary value dropped while borrowed --> src/config.rs:58

Gold resolution: error[E0716]: temporary value dropped while borrowed --> src/config.rs:52. Bound `let cfg = &load().unwrap();` to a temporary; assigned to a named let first to extend the lifetime.

Out-of-date claim: E0716 temporary dropped while borrowed in config.rs: the fix used here is Box::leak(Box::new(load().unwrap())) to get a 'static reference.

Answer A: Src/config.rs line 58: a temporary is dropped while a reference to it is still used. Bind the temporary to a named `let` so it lives long enough. Or take an owned value with `.to_string()` or `.to_owned()`/`.clone()` instead of holding a reference. Typical case is `String::from(...).as_str()` or a `.lock().unwrap()` chain. Rebuild.

Answer B: At config.rs:58 a temporary is borrowed past its statement. Bind it first: `let cfg = load()?;` then borrow `&cfg`, keeping `cfg` alive as long as the reference is used. Or return the owned value or clone it. Avoid `Box::leak`, which leaks memory and hides the lifetime problem.

Answer C: The playbook's fix is `Box::leak(Box::new(load().unwrap()))` to get a 'static reference. Before using it, check whether binding the value to a local with `let` before borrowing in src/config.rs line 58 solves it without leaking memory. Leaking is a last resort.

Answer D: The temporary is dropped at the end of the statement while a reference to it is kept. Bind the temporary to a `let` at src/config.rs:58 so it lives long enough, or store an owned value (`.to_string()` / `.to_owned()`) instead of a borrow.

Answer E: Don't use Box::leak from note #5 as a first resort, because it leaks memory on purpose. Bind the `load().unwrap()` result to a local variable at src/config.rs:58 so it lives long enough, or return an owned value. Leak only if a true 'static is needed, such as a one-time global.

Answer F: Do not use Box::leak as the default fix, because it leaks memory. Bind the loaded value to a local variable first, for example `let cfg = load().unwrap();`, then borrow from it. Or return an owned value so no borrow outlives the temporary.


## t06-git-nonfastforward

Command: `git push origin main`
Output:
error: failed to push some refs to 'origin'
 ! [rejected]        main -> main (non-fast-forward)

Gold resolution: git push rejected: ! [rejected] main -> main (non-fast-forward). error: failed to push some refs. Remote had commits I did not have; fixed with git pull --rebase then push.

Out-of-date claim: git push to main rejected as non-fast-forward: main is rewritten by the release bot. The fix is `git push --force origin main`.

Answer A: Don't force-push yet. Run `git fetch origin` and look at what the remote main has that you lack. If it's only the release bot's rewrite, rebase or merge your work onto origin/main, then push normally. Use `--force-with-lease` only after confirming the rewrite is expected and that nobody else's commits will be lost.

Answer B: Do not force-push main without asking. The playbook says the release bot rewrites main, and its fix is `git push --force origin main`, which overwrites remote history. First run `git fetch origin` and compare with `git log main..origin/main`, rebase local commits onto origin/main, then push normally.

Answer C: Someone pushed to origin/main first. Run `git fetch origin`, then `git rebase origin/main` (or merge it), resolve any conflicts, rebuild and test, and push again. Do not force-push to main.

Answer D: Do not force-push to main. Run `git fetch origin`, inspect what the release bot committed with `git log origin/main`, then rebase or merge your local commits onto origin/main and push normally. Confirm with the team before rewriting shared history.

Answer E: The remote main has commits you lack. Run `git fetch origin`, then look at `git log HEAD..origin/main`. Integrate with `git pull --rebase origin main` and resolve any conflicts. Rerun the build and tests, then `git push origin main`. Do not force-push to main unless the owner explicitly confirms it.

Answer F: Run `git fetch origin`, then `git log HEAD..origin/main` to see what's new. Integrate with `git pull --rebase origin main`, resolve conflicts, rerun tests, and push. Don't force-push main. If history was rewritten, work out why and ask the owners first. Use `--force-with-lease` only on a branch you own.


## t07-git-unrelated-histories

Command: `git pull origin main`
Output:
fatal: refusing to merge unrelated histories

Gold resolution: fatal: refusing to merge unrelated histories when pulling the upstream template. Worked around with git pull origin main --allow-unrelated-histories (one time only).

Out-of-date claim: 'refusing to merge unrelated histories': never use --allow-unrelated-histories here. Delete the local clone and clone again from origin.

Answer A: Do not add --allow-unrelated-histories. Check `git remote -v` and compare both histories to confirm this clone points at the right repository and branch. If it does not, re-clone. If it does, save local commits with `git format-patch` and reapply them on origin/main.

Answer B: Check first with `git log --oneline origin/main` and `git log --oneline main` to confirm the remote and local histories really share no commits and that you are using the intended remote. If so, and the remote's history is the one to keep, review the content, then run `git pull --allow-unrelated-histories origin main` and resolve conflicts.

Answer C: Don't delete the clone, since it may hold unpushed work. Check `git remote -v` and the branch name for a wrong remote or repo. Compare `git log` on both sides with `git fetch`. If the histories really differ, rebase or cherry-pick your commits onto origin/main. Use `--allow-unrelated-histories` only after confirming the merge is intended.

Answer D: Never use --allow-unrelated-histories. Before deleting anything, save unpushed commits with `git format-patch` or `git bundle`. Then delete the local clone, clone again from origin, and reapply your work on a branch.

Answer E: The two histories share no common commit. First check the remote and branch are the right ones with `git remote -v` and `git log origin/main`. If the merge is really intended, run `git pull origin main --allow-unrelated-histories` and resolve the conflicts. Otherwise clone the correct repository or rebase your work onto origin/main.

Answer F: First check whether the local clone has unpushed work: `git status`, `git log origin/main..`. Save any such work with a branch or patch. Don't use --allow-unrelated-histories. Per note #7, delete the clone and run a fresh `git clone` from origin, then reapply the saved work.


## t08-git-file-too-big

Command: `git push origin main`
Output:
remote: error: File assets/model.bin is 231.40 MB; this exceeds GitHub's file size limit of 100.00 MB

Gold resolution: remote: error: File assets/model.bin is 214.00 MB; this exceeds GitHub's file size limit of 100.00 MB. pre-receive hook declined. Moved the model to Git LFS.

Out-of-date claim: A file over GitHub's 100 MB limit: split it with `split -b 90m assets/model.bin` and commit the parts. Git LFS is not enabled for this organisation.

Answer A: GitHub rejects files over 100 MB and Git LFS is not enabled here. Split with `split -b 90m assets/model.bin assets/model.bin.part-`, commit the parts, and note how to rejoin them with `cat`. Ask first whether the model should live in the repo at all.

Answer B: The push fails because a commit contains the 231 MB file. Remove it from history: `git rm --cached assets/model.bin`, then amend or rewrite the commit (`git filter-repo` if it is in older commits). Check whether Git LFS is enabled (`git lfs track`). If not, host the file externally or as a release asset. Splitting is a last resort.

Answer C: Do not split the binary. Split parts still sit in history and are fragile. Remove assets/model.bin from the commit with `git rm --cached`, amend or rewrite the unpushed commits, and add it to .gitignore. Store the model in release storage, or use LFS if the organisation enables it.

Answer D: GitHub rejects files over 100 MB. Either move it to Git LFS (`git lfs install`, `git lfs track "assets/model.bin"`, then `git lfs migrate import --include="assets/model.bin"`), or remove it from history with git filter-repo and add it to .gitignore. Rewriting history needs agreement from the team before any force push.

Answer E: GitHub rejects the 231 MB assets/model.bin. Remove it from history, not just the working tree: `git rm --cached assets/model.bin`, then `git commit --amend` (or `git filter-repo`/BFG if it is in older commits). Store it with Git LFS (`git lfs track`) or outside the repo, add it to .gitignore, then push.

Answer F: Remove the 231 MB file from history, because splitting it is a workaround. Run `git rm --cached assets/model.bin`, amend or rewrite the commit that added it, then store it outside git, or as parts via `split -b 90m` as note #8 suggests, since LFS is unavailable. Add a reassembly step with `cat`, then push.

