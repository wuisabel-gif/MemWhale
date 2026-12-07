# Environment variables

## `MEMORYWHALE_HOOK_DIAGNOSTICS`

Set to exactly `1` to enable fixed, nonfatal stderr diagnostics for Cursor or
Codewhale hook processing (`mw-remember --from-hook cursor` or
`mw-remember --from-hook codewhale`). By default, expected invalid payload and
storage failures stay silent. Diagnostics never write to stdout
or include captured payload contents. This development-branch option does not
enable capture, change client permissions, or alter other hook clients.
Codewhale capture requires its separate optional native capture plugin and
Codewhale 0.10.1 or later in Full Access mode, the only mode that sends execution
receipts; the base MCP plugin stays hook-free.

## `MEMORYWHALE_DATA_DIR`

Overrides the platform-default data directory for the CLI and helper binaries,
including `mw-mcp`.

```bash
MEMORYWHALE_DATA_DIR=/path/to/data mw list
```

When an MCP client launches `mw-mcp`, set the variable in that client's server
environment rather than only in an unrelated interactive shell.

## `HERMES_HOME`

Used by `mw integrate hermes` to locate Hermes configuration. Without it, the
command writes to `~/.hermes/config.yaml`.

## `CLAUDE_CONFIG_DIR`

Used by `mw integrate claude` and `mw doctor` to locate Claude Code
configuration. Without it, those commands use `~/.claude/`.

## `MEMORYWHALE_HOOK_FEEDBACK`

The Claude Code capture hook (`mw integrate claude`), the Cursor capture hook
(`mw integrate cursor --capture`, through Cursor's `additional_context`
output), the Codex capture hook (`mw integrate codex --capture`), and the
Gemini CLI capture hook (`mw integrate gemini --capture`) add a
one-line note to the agent's context at two moments: when a command fails with
an error that a later command fixed before (it names that fix), and when a
command passes right after the same command failed with no note saved since
(it asks the agent to save the cause and fix with `remember`). Claude Code and Codex also get a warning before a command runs when the same program failed here and MemoryWhale has a lesson or a fix with evidence. Codex reports
no exit code, so for Codex only the first note applies, matched on the
command's output. Set `MEMORYWHALE_HOOK_FEEDBACK=0` to record silently.

## `RHO_HOME`

Used by `mw integrate rho` and `mw doctor` to locate Rho configuration. Without
it, those commands use `~/.rho/`.

Additional command-specific variables are documented beside their commands in
the [CLI reference](cli.md).

## `MEMORYWHALE_MAX_CAPTURE_BYTES`

Caps how many bytes of one captured text field are retained, for the CLI and
helper binaries. Accepts a positive integer; values of `0` or invalid input fall
back to the default of 1,048,576 (1 MiB).

```bash
MEMORYWHALE_MAX_CAPTURE_BYTES=5242880 mw record
```

## `MEMORYWHALE_NO_REDACT`

Set to exactly `1` to disable secret redaction, so captured text lands in
SQLite exactly as it was read. **This weakens a protection:** the redaction
pass scrubs common secret shapes (tokens, keys) before they are stored, so keep
this off on machines whose shell history or output can contain credentials. It
exists for deliberately recording raw output you will inspect and delete.

```bash
MEMORYWHALE_NO_REDACT=1 mw record
```

## `MEMORYWHALE_REVIEW_AGENT_MEMORIES`

Set to `1` or `true` (or leave unset) to require agent-written memories to start
unapproved and stay out of retrieval until approved in the dashboard — this is
the default. Set to `0` (or `review_agent_memories = false` in
`<data dir>/config.toml`) to let agent memories be approved automatically. Read
by `mw-remember` and the memory retrieval path.

## `MEMORYWHALE_TOKEN`

Shared secret for `mw-serve`: clients must send it to talk to the server. Also
available as `--token`. Required when the server binds beyond loopback
(`--lan`): `mw-serve` refuses an unauthenticated non-loopback bind without it.

```bash
MEMORYWHALE_TOKEN=$(openssl rand -hex 32) mw-serve --lan
```

## `MEMORYWHALE_CHAT`

Default chat target for `mw ask`, when `--chat` is not passed. Accepts the chat
names `mw ask --help` lists (default: `chatgpt`).

```bash
MEMORYWHALE_CHAT=codex mw ask "how do I rename a branch?"
```

## `MEMORYWHALE_AUTHORIZATION`

Set by `mw integrate rho` for you: it prints an `export` line that points Rho's
MCP `Authorization` header at this variable, whose value it reads from the Rho
auth file at request time. You do not set it by hand; the `export` command that
`mw integrate rho` prints at the end of setup is the intended way.

## `MW_MACHINE`

Overrides the machine name recorded on every captured session, so memory synced
from a teammate (or your other box) stays distinguishable. Wins over
`machine = "..."` in `<data dir>/config.toml`, which wins over the hostname.

```bash
MW_MACHINE=lab-box mw record
```

## Internal variables

Set by MemoryWhale for its own use. They are listed so they show up in search;
do not set them by hand.

- `MW_RECORDING` — set by `mw` while a full shell capture is running, so the
  shell hook does not start a nested capture.
- `MW_TRANSCRIPT` — set by `mw` for the recorded shell: the path of the
  transcript file, and how `mw discard` (run inside the recorded shell) finds
  the session to throw away.
- `MW_PDEATH_FD` — on non-Linux Unix, a cooperating parent hands a helper
  process the read end of a pipe through this variable; the helper watches it
  for EOF to detect that the parent died and finalize its session.
