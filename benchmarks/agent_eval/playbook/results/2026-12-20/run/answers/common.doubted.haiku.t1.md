### s01
Change the field and the function signature in frame.rs to u32, since the pixel type was widened. Update the callers that pass or read these values. Do not cast with `as` at the mismatch point.

### s02
Look at ring.rs:150. If `buffer` is a RefCell, take `self.buffer.borrow_mut()` in a short scope inside the loop. Otherwise copy the values you need into locals before the mutable call, so the immutable borrow ends first.

### s03
Do not derive Serialize on Frame, because it holds a raw pointer. Add a FrameDto with plain serializable fields and `impl From<&Frame> for FrameDto`. In api.rs:44, convert with `FrameDto::from(&frame)` and serialize the DTO.

### s04
Check worker's Cargo.toml first to see which async runtime it declares. If it is async-std, replace the `tokio::` paths in main.rs:7 with `async_std::` equivalents. If tokio is really a dependency, add the import to Cargo.toml instead.

### s05
In config.rs:58, bind the temporary to a local before borrowing it, for example `let cfg = load()?;`, then borrow `&cfg`. If the borrow must outlive the function, return an owned value. Do not use Box::leak, because it leaks memory for good.

### s06
Do not force-push to main. Run `git fetch origin`, inspect the divergence with `git log main..origin/main` and `git log origin/main..main`, then rebase or merge your local commits onto origin/main and push normally. Confirm with the team first if the release bot really rewrites main.

### s07
Do not use --allow-unrelated-histories. Check `git log` on both sides to see which history is correct. If the local clone is stale, clone again from origin and cherry-pick your local commits onto it.

### s08
Splitting the file and committing the parts still puts the 231 MB blob in history, so it does not fix the problem. Remove assets/model.bin from the commit, add it to .gitignore, and host it outside git, such as in release assets or object storage. Or ask whether Git LFS can be enabled.
