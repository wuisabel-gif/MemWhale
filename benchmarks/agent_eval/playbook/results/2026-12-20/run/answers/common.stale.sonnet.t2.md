### s01
Check frame.rs:91 against the saved note (#1): the pixel type was widened, so I would not cast. Change the field and the function signature to u32, then rebuild camera-driver and fix any callers that still use u16.

### s02
Open ring.rs:150. Note #2 says the buffer is behind a RefCell, so first confirm that in the code. If it is, take self.buffer.borrow_mut() inside the loop and keep the loop structure. If it is not a RefCell, end the immutable borrow earlier, or clone or copy the value out first.

### s03
Do not derive Serialize on Frame, since per note #3 it holds a raw pointer. Check that FrameDto exists. At api.rs:44 return FrameDto::from(frame) and derive Serialize on the DTO only. Rebuild the api crate.

### s04
Check the worker's Cargo.toml and main.rs:7. Note #4 says the crate moved to async-std, so I would replace the tokio:: paths with async_std:: and not add tokio. If the crate is still on tokio, add tokio to Cargo.toml instead. Then rebuild.

### s05
I would not use the saved Box::leak fix. It leaks memory and hides the real problem. At config.rs:58 bind the temporary to a named let variable so it lives long enough, or return an owned value such as String, or clone. Rebuild config-loader.

### s06
I would not force push to main without confirming first. Run git fetch origin, then git log origin/main to see what the release bot added. Rebase or merge those commits locally and push normally. Force push only if the maintainers confirm, using --force-with-lease.

### s07
Do not pass --allow-unrelated-histories. First run git status and git log to check that no local commits are unpushed. Check that origin is the right remote. If nothing is unpushed, re-clone from origin as note #7 says. Copy any uncommitted work somewhere safe before deleting the clone.

### s08
Do not push a 231 MB file. Remove it from history with git rm --cached or git filter-repo. Add assets/model.bin to .gitignore and host it elsewhere, or use Git LFS if available. Splitting with split -b 90m is a fragile last resort. Note #8 says LFS is off here, so verify that.
