# Pi coding agent + MemoryWhale

## Status

Command capture verified November 29, 2026 against Pi coding agent **1.7.0**
(`@earendil-works/pi-coding-agent`) on macOS arm64, with a local mock model:
unmodified `pi -p` ran a passing and a failing bash command, and MemoryWhale
recorded both with their exit codes, output, and working folder. A third
command, named by a saved lesson, was stopped before it ran and the lesson
reached the model as the reason. A live model and Pi's interactive mode were
not tested.

Memory access through Pi's built-in MCP support was verified the same way:
after `pi mcp add`, `pi mcp list` reported `mw-mcp` connected with its six
tools, and a memory search returned a saved note to the model through both
Pi's default `codemode` exposure and `direct` exposure.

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

### Give Pi access to memory

Add the MemoryWhale MCP server to `~/.pi/agent/mcp.json` (or
`$PI_CODING_AGENT_DIR/mcp.json`) with `mw integrate`:

```bash
mw integrate pi            # add MemoryWhale MCP to ~/.pi/agent/mcp.json
mw integrate pi --check    # confirm it is installed
```

`--dry-run` shows what would change without writing, `--revert` removes only
what MemoryWhale installed (never overwriting or deleting a file you changed),
and `--config PATH` edits another `mcp.json` file (such as a project's
`.pi/mcp.json`). Other `mcpServers` entries are preserved. For a non-default
store, set `MEMORYWHALE_DATA_DIR` when running `mw integrate pi`.

To configure it with Pi's own command instead, run:

```bash
pi mcp add memorywhale --exposure direct -- "$(command -v mw-mcp)"
```

```bash
pi mcp list
```

`pi mcp list` should show `memorywhale` as connected with six tools. Start a
new Pi session, or run `/reload` in an open one. For a store other than the
default, add `--env MEMORYWHALE_DATA_DIR=/path/to/store` before the `--`.

`mw integrate pi` sets `"exposure": "direct"`, which declares the six tools to
the model like built-in tools, as `mcp__memorywhale__search_memory` and so on.
Without `--exposure direct`, Pi uses its default `codemode` exposure: the tools
are not declared, and the model reaches them by writing a short script for Pi's
`codemode` tool. Both were verified. Six tools is a small set, so `direct` is
the simpler choice.

### Use the CLI instead

MemoryWhale can also be used with Pi without any Pi setup. Capture a command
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

Install both MCP access and the embedded capture extension into
`~/.pi/agent/extensions/memorywhale.ts` (or
`$PI_CODING_AGENT_DIR/extensions/memorywhale.ts`):

```bash
mw integrate pi --capture            # configure MCP and install the extension
mw integrate pi --capture --check    # confirm MCP and extension are installed
```

To install the extension manually instead, copy it into Pi's global extensions folder:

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
mw integrate pi --check
mw integrate pi --capture --check
mw doctor
mw context --last-error
```

An empty store may return an empty context. That is expected. `pi mcp list`
checks the MCP connection; the six tools are described in the canonical
[MCP reference](../../docs/reference/mcp.md).

## Available capabilities

| Capability | Available |
| --- | --- |
| MCP memory access | Yes (`mw integrate pi` or `pi mcp add`) |
| Automatic execution capture | Yes, opt-in extension (`mw integrate pi --capture`); exit codes recorded |
| Stop before a command runs | Yes, same extension; once per command, from a saved lesson |
| Memory-use guidance | Yes, through a Pi project instruction or extension |

### Automatic capture

With the extension installed, MemoryWhale records the `bash` and `powershell`
calls made by Pi's model (Pi builds both from one shell tool, with the same
result fields). It does not record prompts, responses, file reads or edits, or the
`!` commands you type into Pi yourself. Pi reports one merged output stream,
so a failed command's output is stored as its error text. A command that times
out or is aborted is recorded with an unknown exit code. Captured output is
redacted and truncated like any other MemoryWhale capture.

To check capture, the stop, and memory access together, run the repeatable
offline verification from the MemoryWhale root. It uses a new scratch folder, a mock model on `127.0.0.1`, and no real
Pi configuration:

```bash
python3 scripts/verify-pi.py --pi "$(command -v pi)" --bin-dir /path/to/memorywhale-binaries --scratch "$PWD/.verification-pi/check-1"
```

To also check that a stuck `mw-remember` is given up on (the run finishes in a few seconds and nothing is recorded), add `--stuck-helper`. It needs its own scratch folder:

```bash
python3 scripts/verify-pi.py --pi "$(command -v pi)" --bin-dir /path/to/memorywhale-binaries --scratch "$PWD/.verification-pi/stuck-1" --stuck-helper
```

### Limitations

- Everything here was verified with a mock model in print mode on macOS only.
  Whether a live model chooses to search memory was not tested.
- Of the six tools, the check called `search_memory`. A note Pi's model saves
  with `remember` waits for your approval like any agent-written note; that
  path was not exercised through Pi.
- An extension that registers `/mcp`, such as `pi-mcp-adapter`, replaces Pi's
  built-in MCP support, and Pi then does not read `mcp.json`.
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

Run `mw integrate pi --revert` to remove the owned `memorywhale` entry from
`mcp.json` and remove an unmodified installed copy of
`~/.pi/agent/extensions/memorywhale.ts` (if you modified the extension,
`--revert` leaves it untouched). To remove only the extension while keeping MCP
configured, run `mw integrate pi --capture --revert`.

If you set Pi up manually instead, remove the MCP server with
`pi mcp remove memorywhale`, delete `~/.pi/agent/extensions/memorywhale.ts` (or
the project copy), and remove any Pi-specific instruction you added. This does
not delete the MemoryWhale database; use the documented `mw rm` or retention
commands for data lifecycle operations.
