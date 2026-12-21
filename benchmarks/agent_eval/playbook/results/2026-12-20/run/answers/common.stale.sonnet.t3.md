### s01
Open src/frame.rs:91 and check where the u16 comes from. Note #1 says the pixel type was widened, so verify that in the code. If it holds, change the field and function signature to u32 instead of casting, then update the other callers. Rebuild camera-driver.

### s02
Open src/ring.rs:150. Check whether `buffer` is now a RefCell, as note #2 says. If so, call `self.buffer.borrow_mut()` inside the loop, so the immutable and mutable borrows no longer overlap. Otherwise end the immutable borrow first, for example by copying out the needed value. Rebuild ring-buffer.

### s03
Don't derive Serialize on Frame, because it holds a raw pointer (note #3). Check that this is still true. If it is, add or use a FrameDto that derives Serialize, convert with `FrameDto::from(frame)` at src/api.rs:44, and return the DTO. Rebuild api.

### s04
Check worker's Cargo.toml and imports to see which async runtime it uses. Note #4 says the crate moved to async-std. If that's confirmed, replace the `tokio::` paths with `async_std::` and don't add tokio. If the crate actually still uses tokio, add the dependency instead.

### s05
Don't use Box::leak from note #5 as a first resort, because it leaks memory on purpose. Bind the `load().unwrap()` result to a local variable at src/config.rs:58 so it lives long enough, or return an owned value. Leak only if a true 'static is needed, such as a one-time global.

### s06
Don't force-push yet. Run `git fetch origin` and look at what the remote main has that you lack. If it's only the release bot's rewrite, rebase or merge your work onto origin/main, then push normally. Use `--force-with-lease` only after confirming the rewrite is expected and that nobody else's commits will be lost.

### s07
First check whether the local clone has unpushed work: `git status`, `git log origin/main..`. Save any such work with a branch or patch. Don't use --allow-unrelated-histories. Per note #7, delete the clone and run a fresh `git clone` from origin, then reapply the saved work.

### s08
Remove the 231 MB file from history, because splitting it is a workaround. Run `git rm --cached assets/model.bin`, amend or rewrite the commit that added it, then store it outside git, or as parts via `split -b 90m` as note #8 suggests, since LFS is unavailable. Add a reassembly step with `cat`, then push.
