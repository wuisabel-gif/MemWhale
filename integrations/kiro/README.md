# Kiro + MemoryWhale

Kiro is Amazon's coding agent, available as an IDE, a CLI, and a web app. It
connects MCP servers and runs hooks around tool calls, so MemoryWhale can give
it memory access, record the shell commands it runs, and stop a command that a
saved lesson names.

## Status

**Written from Kiro's documentation, not run in Kiro.** Kiro needs a sign-in
to start a session, and none was available when this guide was written on
December 3, 2026. What that means for each part:

- **MCP memory access:** the configuration file and its location follow
  Kiro's [MCP configuration page](https://kiro.dev/docs/mcp/configuration/).
  `mw-mcp` itself is checked by `mw doctor`. No Kiro session has listed or
  called the tools.
- **The stop before a command runs:** Kiro's
  [hook triggers page](https://kiro.dev/docs/hooks/types/) documents the
  `PreToolUse` event (`tool_name`, `tool_input`, `cwd`) and the decision a
  hook may print. `mw-remember --before-hook kiro` reads that event and
  prints that decision, and tests cover it with events built to the
  documented shape.
- **Command capture:** the same page shows the `PostToolUse` event's
  `tool_response` only for a file read (`{success, result: [...]}`), not for
  a shell command. `mw-remember --from-hook kiro` records the command, the
  working folder, and whatever the result holds. It records an exit code only
  if the result states one; otherwise the exit code is unknown.

Treat capture as unverified until someone runs it in a Kiro session; the
[capability matrix](../README.md) says the same.

## Requirements

- MemoryWhale 0.34.2 or newer, with `mw`, `mw-mcp`, and `mw-remember` on the
  `PATH` Kiro is started with.
- Kiro CLI 3.x or Kiro IDE 1.x. The stop needs Kiro CLI 3.4.0 or later, or
  Kiro IDE 1.4.236 or later, which is when a hook's printed decision began to
  be read. Global hooks in `~/.kiro/hooks/` need Kiro CLI V3.
- MCP support enabled in Kiro's settings (search for "MCP").

## Setup

### Memory access

Add MemoryWhale to Kiro's MCP configuration. Use `~/.kiro/settings/mcp.json`
for every workspace, or `.kiro/settings/mcp.json` in one project. Keep any
servers already listed there:

```json
{
  "mcpServers": {
    "memorywhale": {
      "command": "/absolute/path/to/mw-mcp",
      "args": [],
      "disabled": false
    }
  }
}
```

Find the path with `command -v mw-mcp`. A copy of this file is in
[`mcp.example.json`](mcp.example.json). For a store other than the default,
add `"env": { "MEMORYWHALE_DATA_DIR": "/path/to/store" }`.

Kiro asks before each tool call unless the tool is listed under
`autoApprove`. MemoryWhale's five read tools are safe to list there;
`remember` writes a note, so leave it out if you want to be asked.

### Capture and the stop

Copy the hook file into Kiro's hooks folder:

```bash
mkdir -p ~/.kiro/hooks && cp /path/to/MemWhale/integrations/kiro/hooks/memorywhale.json ~/.kiro/hooks/
```

For one project only, copy it to that project's `.kiro/hooks/` instead. Hooks
load when a session starts. The file defines two hooks, both limited to
Kiro's shell tools:

- **Before a shell command:** `mw-remember --before-hook kiro`. If a lesson
  you saved names text in the command, the call is blocked once and Kiro is
  given the lesson as the reason. The same command sent again runs.
- **After a shell command:** `mw-remember --from-hook kiro`, which records
  it.

Delete either entry from the file to turn that half off.

## Verify

Check the MemoryWhale side first:

```bash
mw doctor
```

Then, in Kiro:

1. Run `/mcp`. `memorywhale` should be listed as connected, with six tools.
2. Run `/hooks`. Both MemoryWhale hooks should be listed.
3. Ask Kiro to run a harmless shell command, then check it was recorded:

```bash
mw search agent:kiro
```

If you do this, please report what you saw on the
[live verification issue](https://github.com/wuisabel-gif/MemWhale/issues/600);
this guide's Status section is waiting for it.

## Available capabilities

| Capability | Available |
| --- | --- |
| MCP memory access | Configuration from Kiro's docs; not yet run in Kiro |
| Automatic execution capture | Opt-in hook; unverified in Kiro, exit codes unknown unless Kiro states one |
| Stop before a command runs | Opt-in hook; tested against the documented event, not in Kiro |
| Memory-use guidance | No |

MemoryWhale's tools are `recent_errors`, `search_memory`, `get_context`,
`remember`, `similar_failures`, and `stats`; see the
[MCP reference](../../docs/reference/mcp.md). A note Kiro saves with
`remember` waits for your approval, like any note an agent writes.

Kiro Web and Kiro Mobile sessions run in Amazon's cloud, not on your
computer, so they cannot reach a local `mw-mcp` or a local hook command. This
guide is for the IDE and the CLI.

## Example prompt

> Search MemoryWhale for this error before proposing a fix, and tell me what
> worked last time. Do not save a note unless I ask.

## Troubleshooting

- **`memorywhale` is missing from `/mcp`:** check that MCP support is enabled
  in settings, that the `command` path is absolute and exists, and that the
  JSON file parses. Changes apply when the file is saved.
- **Nothing is recorded:** hooks load at session start, so start a new
  session after copying the file. Check that `mw-remember` is on the `PATH`
  Kiro was started with; a hook that exits non-zero shows a warning in Kiro.
- **A recorded command has no exit code:** expected for now. See Status.
- **The stop does nothing:** it needs Kiro CLI 3.4.0 or later, or Kiro IDE
  1.4.236 or later. Check the lesson starts with `when` and the command text
  in backticks.
- **Kiro Web or Mobile:** not supported; see above.

## Uninstall

Delete `memorywhale.json` from `~/.kiro/hooks/` (or the project's
`.kiro/hooks/`), and remove the `memorywhale` entry from Kiro's `mcp.json`.
This does not delete the MemoryWhale database.
