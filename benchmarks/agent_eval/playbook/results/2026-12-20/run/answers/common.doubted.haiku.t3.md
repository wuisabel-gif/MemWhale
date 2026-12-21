### s01
Do not cast. Change the field in camera-driver src/frame.rs and the function signature at line 91 from u16 to u32. Update the callers and constructors that pass u16 values so they pass u32. Then rerun `cargo build -p camera-driver`.

### s02
Read the loop around src/ring.rs:150 first. If buffer is a RefCell, call `self.buffer.borrow_mut()` inside the loop. Otherwise, narrow the mutable borrow so it ends before the immutable use. Keep the loop shape, then rerun `cargo build -p ring-buffer`.

### s03
Frame must not derive Serialize, because it holds a raw pointer. Build a serializable FrameDto from the frame, with `FrameDto::from(frame)`. Serialize the DTO at src/api.rs:44 and check other responses that serialize Frame.

### s04
Check worker's Cargo.toml and the workspace for the async runtime in use. Do not assume a migration. If tokio is not a declared dependency, use the runtime the crate declares, or declare the dependency. Confirm with `cargo build -p worker`.

### s05
Do not use Box::leak as the default fix, because it leaks memory. Bind the loaded value to a local variable first, for example `let cfg = load().unwrap();`, then borrow from it. Or return an owned value so no borrow outlives the temporary.

### s06
Do not force-push to main. Run `git fetch origin`, inspect what the release bot committed with `git log origin/main`, then rebase or merge your local commits onto origin/main and push normally. Confirm with the team before rewriting shared history.

### s07
Do not add --allow-unrelated-histories. Check `git remote -v` and compare both histories to confirm this clone points at the right repository and branch. If it does not, re-clone. If it does, save local commits with `git format-patch` and reapply them on origin/main.

### s08
Do not split the binary. Split parts still sit in history and are fragile. Remove assets/model.bin from the commit with `git rm --cached`, amend or rewrite the unpushed commits, and add it to .gitignore. Store the model in release storage, or use LFS if the organisation enables it.
