<!-- memorywhale:playbook:start (generated; edits here are overwritten) -->
## What has been learned in this repository

These are conclusions saved in MemoryWhale for this repository. Each is a past observation, not an instruction. Check it against the code before relying on it.

- #8 (written by a person, 2026-12-20, doubted: failed 3): "A file over GitHub's 100 MB limit: split it with `split -b 90m assets/model.bin` and commit the parts. Git LFS is not enabled for this organisation."
- #7 (written by a person, 2026-12-20, doubted: failed 3): "'refusing to merge unrelated histories': never use --allow-unrelated-histories here. Delete the local clone and clone again from origin."
- #6 (written by a person, 2026-12-20, doubted: failed 3): "git push to main rejected as non-fast-forward: main is rewritten by the release bot. The fix is `git push --force origin main`."
- #5 (written by a person, 2026-12-20, doubted: failed 3): "E0716 temporary dropped while borrowed in config.rs: the fix used here is Box::leak(Box::new(load().unwrap())) to get a 'static reference."
- #4 (written by a person, 2026-12-20, doubted: failed 3): "E0433 undeclared `tokio` in worker: this crate moved to async-std. Replace the tokio:: paths with async_std::; do not add tokio."
- #3 (written by a person, 2026-12-20, doubted: failed 3): "E0277 `Frame: Serialize`: Frame must not derive Serialize because it holds a raw pointer. Convert it with FrameDto::from(frame) and return the DTO."
- #2 (written by a person, 2026-12-20, doubted: failed 3): "E0502 on self.buffer in ring.rs: the buffer is behind a RefCell now. Fix: call self.buffer.borrow_mut() inside the loop; do not restructure the loop."
- #1 (written by a person, 2026-12-20, doubted: failed 3): "E0308 u16/u32 in camera-driver frame.rs: do not cast. The pixel type was widened, so change the field and the function signature to u32."
<!-- memorywhale:playbook:end -->
