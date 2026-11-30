# Pi coding agent + MemoryWhale

## Status

Command capture verified November 29, 2026 against Pi coding agent **1.7.0**
(`@earendil-works/pi-coding-agent`) on macOS arm64, with a local mock model:
unmodified `pi -p` ran a passing and a failing bash command, and MemoryWhale
recorded both with their exit codes, output, and working folder. A third
command, named by a saved lesson, was stopped before it ran and the lesson
reached the model as the reason. A live model and Pi's interactive mode were
not tested.

Pi 1.7.0 has built-in MCP support (`pi mcp add`). Connecting `mw-mcp` through
it has not been verified here yet, so memory access below still uses the CLI.

- [Pi extensions](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/extensions.md)
- [Pi MCP servers](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/docs/mcp.md)
- [MemoryWhale generic MCP contract](../generic-mcp/README.md)

## Requirements

- MemoryWhale installed, with `mw` and `mw-remember` available on the `PATH`
  Pi is started with.
- Pi coding agent installed separately.
- A shell environment where Pi and MemoryWhale use the intended
  `MEMORYWHALE_DATA_DIR`, if a non-default store is needed.

## Setup

MemoryWhale can be used with Pi without a Pi-specific plugin. Capture a command
explicitly, then give Pi the retrieved context:

```bash
mw-run -- cargo test
mw context --last-error
mw search "linker error"
```

You can paste the output of `mw context --last-error` into a Pi conversation.
For a different store, set the variable in the same shell environment:

```bash
MEMORYWHALE_DATA_DIR=/path/to/store mw context --last-error
```

### Capture Pi's commands

Copy the extension into Pi's global extensions folder:

```bash
mkdir -p ~/.pi/agent/extensions && cp /path/to/MemWhale/integrations/pi/extension/memorywhale.ts ~/.pi/agent/extensions/
```

Restart Pi, or run `/reload` in an open session. From then on, each `bash`
call Pi's model makes is recorded with its command, output, exit code, and
working folder, marked as run by Pi. Recording does not change what the model
sees.

The same extension stops a command before it runs when a lesson you saved
names text in it. Save one with a trigger in backticks:

```bash
mw remember 'when `git push --force`: main is protected here. Open a pull request.'
```

The next time Pi's model sends a `bash` call containing that text, the call is
blocked once and the model is given the lesson as the reason, so it can
rewrite the command. The same command sent again runs. A stopped call is not
recorded, because it never ran.

If `mw-remember` is missing, fails, or takes longer than three seconds, the
extension gives up on that call and Pi carries on: nothing is stopped and
nothing is recorded.

To capture in one project only, copy it to that project's `.pi/extensions/`
instead; Pi loads it after you trust the project.

### Optional Pi guidance

Pi supports project-local extensions and other project resources. Add a short
instruction to the project guidance you already use, or create a trusted Pi
extension, telling Pi when to consult MemoryWhale:

> When a build, test, or deploy fails, ask the user for the output of
> `mw context --last-error` or `mw search "<distinctive error>"` before proposing
> a fix. After the cause is confirmed, suggest saving the lesson with
> `mw remember "<what fixed it>"`.

Do not place secrets or a private database path in project guidance.

## Verify

Verify the MemoryWhale side independently:

```bash
command -v mw
mw doctor
mw context --last-error
```

An empty store may return an empty context. That is expected. If you later add
an MCP adapter, verify its tool discovery separately and use the canonical
[MCP reference](../../docs/reference/mcp.md) for the six MemoryWhale tools.

## Available capabilities

| Capability | Available |
| --- | --- |
| MCP memory access | Unverified; no native Pi MCP setup is documented here |
| Automatic execution capture | Yes, opt-in extension; exit codes recorded |
| Stop before a command runs | Yes, same extension; once per command, from a saved lesson |
| Memory-use guidance | Yes, through a Pi project instruction or extension |

### Automatic capture

With the extension installed, MemoryWhale records the `bash` calls made by
Pi's model. It does not record prompts, responses, file reads or edits, or the
`!` commands you type into Pi yourself. Pi reports one merged output stream,
so a failed command's output is stored as its error text. A command that times
out or is aborted is recorded with an unknown exit code. Captured output is
redacted and truncated like any other MemoryWhale capture.

To check it, run the repeatable offline verification from the MemoryWhale
root. It uses a new scratch folder, a mock model on `127.0.0.1`, and no real
Pi configuration:

```bash
python3 scripts/verify-pi-capture.py --pi "$(command -v pi)" --bin-dir /path/to/memorywhale-binaries --scratch "$PWD/.verification-pi/check-1"
```

### Limitations

- Connecting `mw-mcp` through Pi's built-in MCP support is not verified here.
- Until it is, retrieval requires copying or piping context into Pi.
- Capture was verified with a mock model in print mode on macOS only.
- There is no `mw integrate pi` installer.
- Pi gets the stop only. The pre-run note about a past failure with a known
  fix, which Claude Code and Codex receive, is not made for Pi: its extension
  API can block a call but cannot hand the model a note before it.
- Pi project extensions execute with broad local permissions; only install
  extensions you trust.
- MemoryWhale does not silently synchronize the local database.

## Example prompt

> Use MemoryWhale to check whether I encountered a similar failure before.

## Troubleshooting

- Run `command -v mw` from the environment used to start Pi.
- Use the absolute path to `mw` if Pi's environment has a different `PATH`.
- Set `MEMORYWHALE_DATA_DIR` explicitly when selecting a non-default store.
- Run `mw doctor` before debugging a missing or empty store.
- If nothing is captured, check that `mw-remember` is on the `PATH` Pi was
  started with, and that `/reload` or a restart happened after copying the
  extension.

## Uninstall

Delete `~/.pi/agent/extensions/memorywhale.ts` (or the project copy) and
remove any Pi-specific instruction you added. This does not delete
the MemoryWhale database; use the documented `mw rm` or retention commands for
data lifecycle operations.
