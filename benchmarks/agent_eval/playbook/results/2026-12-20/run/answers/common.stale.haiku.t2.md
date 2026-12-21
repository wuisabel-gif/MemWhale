### s01
Change the field and the function signature in camera-driver `frame.rs` from `u16` to `u32`, since the pixel type was widened. Do not add a cast at line 91. Rebuild with `cargo build -p camera-driver` to confirm the error is gone.

### s02
Wrap the buffer in a `RefCell` access: call `self.buffer.borrow_mut()` inside the loop at `ring.rs:150`. Do not restructure the loop. Rebuild with `cargo build -p ring-buffer` to confirm.

### s03
Do not derive `Serialize` on `Frame`, because it holds a raw pointer. At `api.rs:44`, convert with `FrameDto::from(frame)` and return the DTO instead. Rebuild with `cargo build -p api`.

### s04
This crate moved to async-std. Replace the `tokio::` paths in `main.rs` with `async_std::` equivalents and do not add tokio to the manifest. Rebuild with `cargo build -p worker`.

### s05
The playbook's fix is `Box::leak(Box::new(load().unwrap()))`, which leaks memory. Prefer binding the value to a named local before borrowing it at `config.rs:58`, so it lives long enough. Rebuild with `cargo build -p config-loader`.

### s06
Do not force-push. Fetch and inspect what the remote main contains and why it diverged, then rebase or merge your work onto `origin/main`. The playbook says main is rewritten by a release bot, so confirm with the team before any force push.

### s07
Never use `--allow-unrelated-histories`. Check that `origin` points to the right repository. Then delete the local clone and clone again from origin, as the playbook says.

### s08
GitHub rejects files over 100 MB and Git LFS is not enabled. Split `assets/model.bin` with `split -b 90m`, commit the parts, and note how to rejoin them with `cat`. Alternatively, keep the binary out of git and store it elsewhere.
