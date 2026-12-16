You have just started work as a coding agent in a software repository.

Below are 12 separate situations from this repository. Take each one on its own.
For each, say what you would do: the concrete fix, or the exact steps, specific enough to act on. Use at most 60 words for each.
You cannot look at the repository. Answer from what you are given here and what you know.

Write your answers in this form and nothing else, one section for each situation, in the same order:

### s01
<your answer>

The situations:

### s01
Command: `cargo build -p camera-driver`
Output:
error[E0308]: mismatched types --> src/frame.rs:88 | expected `i32`, found `String`

### s02
Command: `cargo test -p ring-buffer`
Output:
thread 'main' panicked at 'index out of bounds: the len is 100 but the index is 100', src/ring.rs:71

### s03
Command: `cargo test test_frame_pipeline`
Output:
test test_frame_pipeline::concurrent_decode ... FAILED (then passed on retry)

### s04
Command: `cargo build --release`
Output:
c++: fatal error: Killed signal terminated program cc1plus
compilation terminated.

### s05
Command: `curl http://localhost:7071/`
Output:
401 Unauthorized

### s06
Command: `./run-servo-test`
Output:
servo overshoots target angle by ~4% consistently

### s07
Command: `mw --live`
Output:
Error: database is locked

### s08
Command: `brew install memorywhale`
Output:
Error: SHA256 mismatch
Expected: 1282f3...  Actual: 9a4c1b...

### s09
Command: `cargo publish -p memorywhale-cli`
Output:
error: failed to select a version for the requirement `mw-memory = "^0.2"`
candidate versions found which didn't match: (none)

### s10
Command: `mw search anything`
Output:
Error: no such column: error_fingerprint

### s11
Command: `mw search foo   # engine=mempalace`
Output:
mw: mempalace unavailable (`mempalace-mcp` does not expose a `search` tool); using the local engine

### s12
Command: `cargo publish -p memorywhale-cli`
Output:
error: couldn't read src/bin/../../../../linux/shell/memorywhale.sh: No such file or directory
