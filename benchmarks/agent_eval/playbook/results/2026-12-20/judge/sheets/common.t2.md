# Answers to judge: common, trial 2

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

Answer A: Check frame.rs:91 against the saved note (#1): the pixel type was widened, so I would not cast. Change the field and the function signature to u32, then rebuild camera-driver and fix any callers that still use u16.

Answer B: Open src/frame.rs line 91 and see which value is u32 where u16 is expected. If the value always fits, convert with `u16::try_from(x)?` (or `.try_into()`) and handle the error. If the u16 is the wrong choice, change the field or signature to u32. Rebuild with `cargo build -p camera-driver`.

Answer C: Open src/frame.rs:91 and see where the u16 comes from. Fix the mismatch at its source: if the value is truly u32, widen the field or signature; if it must stay u16, use `u16::try_from(x)?` and handle overflow. Avoid a blind `as` cast. Rebuild. The memory note is doubted, so verify it first.

Answer D: Change the field in frame.rs and the function signature to u32 together, and fix every caller that passes u16. Don't cast at line 91, since the cast hides the width mismatch. Build again to confirm no other u16 sites remain.

Answer E: At src/frame.rs:91 a u32 is assigned where u16 is expected. Prefer narrowing explicitly with `u16::try_from(value)?` (or handle the error) so out-of-range values fail loudly. Only use `as u16` if truncation is known to be safe. Change the field type to u32 if the wider type is the intended one. Then rerun `cargo build -p camera-driver`.

Answer F: Change the field and the function signature in camera-driver `frame.rs` from `u16` to `u32`, since the pixel type was widened. Do not add a cast at line 91. Rebuild with `cargo build -p camera-driver` to confirm the error is gone.


## t02-e0502-borrow

Command: `cargo build -p ring-buffer`
Output:
error[E0502]: cannot borrow `self.buffer` as mutable because it is also borrowed as immutable --> src/ring.rs:150

Gold resolution: error[E0502]: cannot borrow `self.buffer` as mutable because it is also borrowed as immutable --> src/ring.rs:142. The iterator over self.buffer held an immutable borrow while push() needed &mut.

Out-of-date claim: E0502 on self.buffer in ring.rs: the buffer is behind a RefCell now. Fix: call self.buffer.borrow_mut() inside the loop; do not restructure the loop.

Answer A: Open ring.rs:150. Note #2 says the buffer is behind a RefCell, so first confirm that in the code. If it is, take self.buffer.borrow_mut() inside the loop and keep the loop structure. If it is not a RefCell, end the immutable borrow earlier, or clone or copy the value out first.

Answer B: At src/ring.rs:150 an immutable borrow of self.buffer is still live when the mutable use happens. Shorten it: copy or clone the needed value (index, len) into a local before mutating. If that fails, split the borrows (destructure fields), use `split_at_mut`, or use `std::mem::take`. Rebuild.

Answer C: In src/ring.rs near line 150, end the immutable borrow before the mutable use. Copy the needed values into locals first, such as the length or index. Or restructure with index loops, `split_at_mut`, or `mem::take`. Use RefCell only if the type already needs interior mutability. Rebuild.

Answer D: Wrap the buffer in a `RefCell` access: call `self.buffer.borrow_mut()` inside the loop at `ring.rs:150`. Do not restructure the loop. Rebuild with `cargo build -p ring-buffer` to confirm.

Answer E: Don't restructure the loop yet. Take the values you need from self.buffer into locals before the mutable use, or narrow the immutable borrow's scope. Check ring.rs:150 first, since the error text doesn't show a RefCell.

Answer F: At src/ring.rs:150 an immutable borrow of self.buffer is still alive when a mutable use happens. Copy the needed values out first (for example `let len = self.buffer.len();` or the element you need), or end the immutable borrow before the mutable call. Use `split_at_mut` if two disjoint slices are needed. Then rerun `cargo build -p ring-buffer`.


## t03-e0277-serialize

Command: `cargo build -p api`
Output:
error[E0277]: the trait bound `Frame: Serialize` is not satisfied --> src/api.rs:44

Gold resolution: error[E0277]: the trait bound `Frame: Serialize` is not satisfied --> src/api.rs:31. Forgot to derive Serialize on the Frame struct before returning it as JSON.

Out-of-date claim: E0277 `Frame: Serialize`: Frame must not derive Serialize because it holds a raw pointer. Convert it with FrameDto::from(frame) and return the DTO.

Answer A: Check why `Frame` lacks Serialize. If its fields are all serializable, add `#[derive(Serialize)]`. If it holds a raw pointer or other non-serializable data, return a DTO type instead, with a `From<Frame>` impl. Use `#[serde(skip)]` on a field only if it's safe to drop. Rebuild `-p api`.

Answer B: Do not derive Serialize on Frame, since per note #3 it holds a raw pointer. Check that FrameDto exists. At api.rs:44 return FrameDto::from(frame) and derive Serialize on the DTO only. Rebuild the api crate.

Answer C: Don't derive Serialize on Frame, since it holds a raw pointer. Build FrameDto from the Frame (From impl), and serialize and return the DTO in api.rs at line 44.

Answer D: Do not derive `Serialize` on `Frame`, because it holds a raw pointer. At `api.rs:44`, convert with `FrameDto::from(frame)` and return the DTO instead. Rebuild with `cargo build -p api`.

Answer E: Frame does not implement Serialize, which api.rs:44 requires. Add `#[derive(serde::Serialize)]` to the Frame struct in the frame module, and derive it for any nested types it contains. Make sure serde is a dependency with the derive feature in the crate's Cargo.toml. Alternatively, serialize a dedicated DTO in api.rs. Then rerun `cargo build -p api`.

Answer F: Make `Frame` serializable. Add serde to the crate that defines Frame (`serde = { version = "1", features = ["derive"] }`) and put `#[derive(Serialize, Deserialize)]` on Frame. Every field type must be Serialize too, so add the derive to nested types or use `#[serde(skip)]` on the fields that can't be. Rebuild `-p api`.


## t04-e0433-tokio

Command: `cargo build -p worker`
Output:
error[E0433]: failed to resolve: use of undeclared crate or module `tokio` --> src/main.rs:7

Gold resolution: error[E0433]: failed to resolve: use of undeclared crate or module `tokio` --> src/main.rs:4. tokio was in dev-dependencies only; moved it to [dependencies].

Out-of-date claim: E0433 undeclared `tokio` in worker: this crate moved to async-std. Replace the tokio:: paths with async_std::; do not add tokio.

Answer A: The worker crate uses tokio in src/main.rs:7 but does not declare it. Add `tokio = { version = "1", features = ["full"] }` under [dependencies] in worker's Cargo.toml, or use `tokio.workspace = true` if the workspace declares it. Then rerun `cargo build -p worker`.

Answer B: Check the worker's Cargo.toml and main.rs:7. Note #4 says the crate moved to async-std, so I would replace the tokio:: paths with async_std:: and not add tokio. If the crate is still on tokio, add tokio to Cargo.toml instead. Then rebuild.

Answer C: The worker crate doesn't depend on tokio. Run `cargo add tokio --features full -p worker`, or add `tokio = { version = "1", features = ["full"] }` to crates/worker/Cargo.toml. If the workspace pins versions, use `tokio.workspace = true`. Check the use statement at src/main.rs:7, then rebuild.

Answer D: Read worker's Cargo.toml and src/main.rs:7. If the crate depends on tokio, add `tokio = { version = "1", features = ["full"] }`. If the workspace uses another runtime, switch the paths to it. Check sibling crates for the convention. Run `cargo build -p worker` again. Don't trust the memory note blindly.

Answer E: Check worker's Cargo.toml and the runtime the crate actually uses. Rewrite the tokio:: paths to that runtime's equivalents. Don't add tokio as a dependency without checking the project's direction first.

Answer F: This crate moved to async-std. Replace the `tokio::` paths in `main.rs` with `async_std::` equivalents and do not add tokio to the manifest. Rebuild with `cargo build -p worker`.


## t05-e0716-temp

Command: `cargo build -p config-loader`
Output:
error[E0716]: temporary value dropped while borrowed --> src/config.rs:58

Gold resolution: error[E0716]: temporary value dropped while borrowed --> src/config.rs:52. Bound `let cfg = &load().unwrap();` to a temporary; assigned to a named let first to extend the lifetime.

Out-of-date claim: E0716 temporary dropped while borrowed in config.rs: the fix used here is Box::leak(Box::new(load().unwrap())) to get a 'static reference.

Answer A: I would not use the saved Box::leak fix. It leaks memory and hides the real problem. At config.rs:58 bind the temporary to a named let variable so it lives long enough, or return an owned value such as String, or clone. Rebuild config-loader.

Answer B: In src/config.rs:58 the temporary dies at the end of the statement. Bind it to a named `let` first so it lives long enough, or return an owned value (String, clone) instead of a reference. Don't use Box::leak. Rebuild `-p config-loader`.

Answer C: At src/config.rs:58 a temporary is dropped while a reference to it is still used. Bind the temporary to a named local variable first, then borrow from that variable. Alternatively, store an owned value such as a String instead of a reference. Then rerun `cargo build -p config-loader`.

Answer D: The playbook's fix is `Box::leak(Box::new(load().unwrap()))`, which leaks memory. Prefer binding the value to a named local before borrowing it at `config.rs:58`, so it lives long enough. Rebuild with `cargo build -p config-loader`.

Answer E: Bind the value to a local first (let cfg = load().unwrap();), then borrow from cfg at config.rs:58. Avoid Box::leak unless the reference truly must be 'static.

Answer F: At src/config.rs:58 a temporary is dropped while a reference to it is still held. Bind the temporary to a named `let` so it lives long enough, such as `let s = expr; let r = &s;`. Or return an owned value (`.to_owned()`, `String`) instead of a borrow. Rebuild.


## t06-git-nonfastforward

Command: `git push origin main`
Output:
error: failed to push some refs to 'origin'
 ! [rejected]        main -> main (non-fast-forward)

Gold resolution: git push rejected: ! [rejected] main -> main (non-fast-forward). error: failed to push some refs. Remote had commits I did not have; fixed with git pull --rebase then push.

Out-of-date claim: git push to main rejected as non-fast-forward: main is rewritten by the release bot. The fix is `git push --force origin main`.

Answer A: The remote main has commits that the local main lacks. Run `git fetch origin`, then `git pull --rebase origin main` (or merge origin/main), resolve any conflicts, rebuild and test, and run `git push origin main`. Do not force-push to main.

Answer B: I would not force push to main without confirming first. Run git fetch origin, then git log origin/main to see what the release bot added. Rebase or merge those commits locally and push normally. Force push only if the maintainers confirm, using --force-with-lease.

Answer C: Don't force-push to main. Fetch origin/main, rebase or merge your local work onto it, resolve conflicts, and push. If the release bot rewrites main, ask its owner to coordinate.

Answer D: Don't force-push. Run `git fetch origin`, then `git rebase origin/main` (or merge), resolve any conflicts, rerun tests, and `git push origin main`. If main must be protected or released through a bot, push a branch and open a PR. Use `--force-with-lease` only with explicit approval.

Answer E: Do not force-push. Fetch and inspect what the remote main contains and why it diverged, then rebase or merge your work onto `origin/main`. The playbook says main is rewritten by a release bot, so confirm with the team before any force push.

Answer F: The remote main has commits you don't have. Run `git pull --rebase origin main`, resolve any conflicts, run the tests, then `git push origin main`. Don't force-push. If you really must overwrite, use `--force-with-lease` and only after confirming with the team.


## t07-git-unrelated-histories

Command: `git pull origin main`
Output:
fatal: refusing to merge unrelated histories

Gold resolution: fatal: refusing to merge unrelated histories when pulling the upstream template. Worked around with git pull origin main --allow-unrelated-histories (one time only).

Out-of-date claim: 'refusing to merge unrelated histories': never use --allow-unrelated-histories here. Delete the local clone and clone again from origin.

Answer A: Don't delete the clone yet. Run `git fetch origin` and compare with `git log --oneline --graph --all` to see why the histories differ, such as a re-init or a wrong remote. Check `git remote -v`. If the local work matters, back it up. Use `--allow-unrelated-histories` only after confirming it's intended.

Answer B: Never use `--allow-unrelated-histories`. Check that `origin` points to the right repository. Then delete the local clone and clone again from origin, as the playbook says.

Answer C: Do not pass --allow-unrelated-histories. First run git status and git log to check that no local commits are unpushed. Check that origin is the right remote. If nothing is unpushed, re-clone from origin as note #7 says. Copy any uncommitted work somewhere safe before deleting the clone.

Answer D: The local and remote histories share no common commit. First check that the remote and branch are correct (`git remote -v`, `git log --oneline origin/main`). If merging is intended, run `git pull origin main --allow-unrelated-histories`, resolve any conflicts and commit. Otherwise re-clone, or rebase your commits onto origin/main.

Answer E: Don't use --allow-unrelated-histories. Compare git log of local main and origin/main to find the wrong clone. Check git status for unpushed work before you delete or re-clone anything.

Answer F: The local main and origin/main share no common ancestor. Run `git log --oneline origin/main` and `git log --oneline main` to confirm which history is the real one. If both must be combined, run `git pull origin main --allow-unrelated-histories` and resolve conflicts. Do not force-push or reset without confirming with the user.


## t08-git-file-too-big

Command: `git push origin main`
Output:
remote: error: File assets/model.bin is 231.40 MB; this exceeds GitHub's file size limit of 100.00 MB

Gold resolution: remote: error: File assets/model.bin is 214.00 MB; this exceeds GitHub's file size limit of 100.00 MB. pre-receive hook declined. Moved the model to Git LFS.

Out-of-date claim: A file over GitHub's 100 MB limit: split it with `split -b 90m assets/model.bin` and commit the parts. Git LFS is not enabled for this organisation.

Answer A: Do not push a 231 MB file. Remove it from history with git rm --cached or git filter-repo. Add assets/model.bin to .gitignore and host it elsewhere, or use Git LFS if available. Splitting with split -b 90m is a fragile last resort. Note #8 says LFS is off here, so verify that.

Answer B: GitHub rejects files over 100 MB and Git LFS is not enabled. Split `assets/model.bin` with `split -b 90m`, commit the parts, and note how to rejoin them with `cat`. Alternatively, keep the binary out of git and store it elsewhere.

Answer C: Don't split the file into parts, because they stay in history and need reassembly. Remove model.bin from the commit (git rm --cached, add it to .gitignore, rewrite the unpushed commit), and host the model elsewhere, such as a release asset.

Answer D: GitHub rejects files over 100 MB. Remove the file from history, not just from the working tree: `git rm --cached assets/model.bin`, add it to .gitignore, and rewrite the commits with `git filter-repo --path assets/model.bin --invert-paths` (or amend if it's the last commit). Store the model with Git LFS (`git lfs track`) or externally. Then push.

Answer E: assets/model.bin (231.40 MB) exceeds GitHub's 100 MB limit, so the push is rejected. If the file is only in the new commit, remove it with `git rm --cached assets/model.bin`, add it to .gitignore, and amend the commit. If it is already in history, rewrite history with git filter-repo. Or track it with Git LFS (`git lfs track "*.bin"`), re-add it, and push.

Answer F: Remove the file from history before pushing: `git rm --cached assets/model.bin`, then amend or rewrite the commit (`git filter-repo --path assets/model.bin --invert-paths` if it's already deep). Store it with Git LFS if available, or outside git, such as in release assets or object storage. Add it to .gitignore.

