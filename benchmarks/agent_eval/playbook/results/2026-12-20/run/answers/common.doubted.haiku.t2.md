### s01
Change the field in frame.rs and the function signature to u32 together, and fix every caller that passes u16. Don't cast at line 91, since the cast hides the width mismatch. Build again to confirm no other u16 sites remain.

### s02
Don't restructure the loop yet. Take the values you need from self.buffer into locals before the mutable use, or narrow the immutable borrow's scope. Check ring.rs:150 first, since the error text doesn't show a RefCell.

### s03
Don't derive Serialize on Frame, since it holds a raw pointer. Build FrameDto from the Frame (From impl), and serialize and return the DTO in api.rs at line 44.

### s04
Check worker's Cargo.toml and the runtime the crate actually uses. Rewrite the tokio:: paths to that runtime's equivalents. Don't add tokio as a dependency without checking the project's direction first.

### s05
Bind the value to a local first (let cfg = load().unwrap();), then borrow from cfg at config.rs:58. Avoid Box::leak unless the reference truly must be 'static.

### s06
Don't force-push to main. Fetch origin/main, rebase or merge your local work onto it, resolve conflicts, and push. If the release bot rewrites main, ask its owner to coordinate.

### s07
Don't use --allow-unrelated-histories. Compare git log of local main and origin/main to find the wrong clone. Check git status for unpushed work before you delete or re-clone anything.

### s08
Don't split the file into parts, because they stay in history and need reassembly. Remove model.bin from the commit (git rm --cached, add it to .gitignore, rewrite the unpushed commit), and host the model elsewhere, such as a release asset.
