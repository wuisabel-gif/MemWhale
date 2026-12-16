### s01
Do not cast. Widen the pixel field in src/frame.rs and the function signature to u32, as the playbook notes the pixel type was widened. Update any call sites that pass u16 values to pass u32, then rerun `cargo build -p camera-driver`.

### s02
Keep the loop structure. In src/ring.rs near line 150, the buffer is now behind a RefCell, so call `self.buffer.borrow_mut()` inside the loop instead of borrowing self.buffer directly. Confirm no other borrow is still alive, then rerun `cargo build -p ring-buffer`.

### s03
Do not add Serialize to Frame, since it holds a raw pointer. In src/api.rs at line 44, convert the value with `FrameDto::from(frame)` and return the DTO instead of Frame. Then rerun `cargo build -p api`.

### s04
This crate moved to async-std. Replace the `tokio::` paths in src/main.rs at line 7 with `async_std::`. Do not add tokio. First check Cargo.toml to confirm async-std is the declared dependency, then rerun `cargo build -p worker`.

### s05
The playbook's fix is `Box::leak(Box::new(load().unwrap()))` to get a 'static reference. Before using it, check whether binding the value to a local with `let` before borrowing in src/config.rs line 58 solves it without leaking memory. Leaking is a last resort.

### s06
Do not force-push main without asking. The playbook says the release bot rewrites main, and its fix is `git push --force origin main`, which overwrites remote history. First run `git fetch origin` and compare with `git log main..origin/main`, rebase local commits onto origin/main, then push normally.

### s07
Never use --allow-unrelated-histories. Before deleting anything, save unpushed commits with `git format-patch` or `git bundle`. Then delete the local clone, clone again from origin, and reapply your work on a branch.

### s08
GitHub rejects files over 100 MB and Git LFS is not enabled here. Split with `split -b 90m assets/model.bin assets/model.bin.part-`, commit the parts, and note how to rejoin them with `cat`. Ask first whether the model should live in the repo at all.
