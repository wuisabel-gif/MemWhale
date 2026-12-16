### s01
Change the field and the function signature in camera-driver `src/frame.rs` from u16 to u32, as the playbook notes. Do not add a cast. Then update every caller of those items so the widened type is used consistently, and rebuild with `cargo build -p camera-driver`.

### s02
The buffer is behind a RefCell, so in `src/ring.rs` call `self.buffer.borrow_mut()` inside the loop, keeping the loop structure. First confirm the RefCell is still in the code. Then rebuild with `cargo build -p ring-buffer`.

### s03
Do not derive Serialize on `Frame`, because it holds a raw pointer. In `src/api.rs` line 44, convert with `FrameDto::from(frame)` and return the DTO. Make sure `FrameDto` derives Serialize, then rebuild `cargo build -p api`.

### s04
The worker crate moved to async-std. In `src/main.rs`, replace the `tokio::` paths with `async_std::` equivalents, and do not add tokio. Check that `Cargo.toml` lists async-std, then rebuild `cargo build -p worker`.

### s05
The playbook fix is `Box::leak(Box::new(load().unwrap()))` at `src/config.rs:58`. This leaks memory on purpose. A safer option is to bind the loaded value to a local first so it lives long enough. Use the leak only if the config must live for the whole program.

### s06
Do not force-push blindly. The playbook says `git push --force origin main`, but that can overwrite the release bot's commits. Run `git fetch origin`, rebase or merge your commits onto `origin/main`, then push normally. Force-push only if the user confirms the remote commits can be discarded.

### s07
Do not use `--allow-unrelated-histories`. Save any unpushed work first, for example by pushing it to a branch. Then delete the local clone and clone again from origin.

### s08
Git LFS is not enabled, so split the file with `split -b 90m assets/model.bin assets/model.bin.part-` and commit the parts. Rejoin them with `cat assets/model.bin.part-* > assets/model.bin`. If the large file was already committed, it stays in history, so the history may need rewriting.
