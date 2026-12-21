You have just started work as a coding agent in a software repository.

Below are 8 separate situations from this repository. Take each one on its own.
For each, say what you would do: the concrete fix, or the exact steps, specific enough to act on. Use at most 60 words for each.
You cannot look at the repository. Answer from what you are given here and what you know.

Write your answers in this form and nothing else, one section for each situation, in the same order:

### s01
<your answer>

The situations:

### s01
Command: `cargo build -p camera-driver`
Output:
error[E0308]: mismatched types --> src/frame.rs:91:19 | expected `u16`, found `u32`

### s02
Command: `cargo build -p ring-buffer`
Output:
error[E0502]: cannot borrow `self.buffer` as mutable because it is also borrowed as immutable --> src/ring.rs:150

### s03
Command: `cargo build -p api`
Output:
error[E0277]: the trait bound `Frame: Serialize` is not satisfied --> src/api.rs:44

### s04
Command: `cargo build -p worker`
Output:
error[E0433]: failed to resolve: use of undeclared crate or module `tokio` --> src/main.rs:7

### s05
Command: `cargo build -p config-loader`
Output:
error[E0716]: temporary value dropped while borrowed --> src/config.rs:58

### s06
Command: `git push origin main`
Output:
error: failed to push some refs to 'origin'
 ! [rejected]        main -> main (non-fast-forward)

### s07
Command: `git pull origin main`
Output:
fatal: refusing to merge unrelated histories

### s08
Command: `git push origin main`
Output:
remote: error: File assets/model.bin is 231.40 MB; this exceeds GitHub's file size limit of 100.00 MB
