### s01
Open src/frame.rs:91 and confirm the pixel field is now u32. If so, change the field and the function signature to u32 instead of casting, then fix callers. Rebuild camera-driver. If the field is still u16, check which side changed first.

### s02
Check ring.rs:150. If self.buffer is a RefCell, use self.buffer.borrow_mut() inside the loop. If it is a plain field, end the immutable borrow first (copy the index or length into a local, or collect then mutate). Rebuild ring-buffer.

### s03
Do not derive Serialize on Frame, since it holds a raw pointer. At api.rs:44 convert with FrameDto::from(frame) and return the DTO. First confirm FrameDto exists and derives Serialize. Rebuild api.

### s04
Check worker's Cargo.toml and imports. If the crate uses async-std, replace the tokio:: paths in src/main.rs with async_std:: and do not add tokio. If the code really needs tokio, ask before adding the dependency. Rebuild worker.

### s05
Skip the Box::leak workaround, which leaks memory. At config.rs:58 bind the temporary to a named let so it outlives the borrow, or return an owned value (clone or String) instead of a reference. Rebuild config-loader.

### s06
Do not force-push main. Run git fetch origin, look at git log origin/main..main and main..origin/main, then git rebase origin/main (or merge) and push normally. Only force-push with --force-with-lease if the user explicitly confirms the bot rewrite.

### s07
Do not use --allow-unrelated-histories. Check git remote -v and the branch first. Make sure no local commits are unpushed, and save any local work elsewhere. Then delete the clone and re-clone from origin, as the note advises.

### s08
The commit already contains the 231 MB file, so splitting alone will not fix the push. Remove it from that commit (git reset --soft HEAD~1, unstage assets/model.bin). Then run split -b 90m assets/model.bin, commit the parts, and push. Check LFS availability first.
