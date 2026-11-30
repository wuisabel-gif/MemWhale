# Waku Agent + MemoryWhale

Waku Agent is an open-source personal assistant with its own local memory and
an MCP connector. This integration supplies a separate local debugging-memory
server and optional guidance, without replacing Waku's facts, conversations,
persona, or procedural memory.

## Status

Verified November 29, 2026 against Waku source
[`9d8a8529`](https://github.com/ShenSeanChen/waku-agent/tree/9d8a8529ec07fe72bbb76b4ba0e886d820d9d825)
(declares **0.1.19**), Python 3.12.13, MCP SDK 2.3.0, and MemoryWhale 0.30.0.
See [verification evidence and limits](VERIFICATION.md). This identifies the
exact source tested, not every wheel or later release bearing a similar version.
The earlier record, for Waku 0.1.8 on September 16, 2026, no longer describes
current Waku.

The unmodified native Waku application, registry, and loop registered six
MemoryWhale tools, loaded them through Waku's own `load_tools`, saved a pending
agent note, retrieved approved evidence in a fresh process, and continued
working after MCP disconnection. The model was scripted through Waku's normal
injection seam; live-model judgment and the interactive gateways were not
tested.

**Changed since 0.1.8: tools load on demand.** Current Waku registers another
service's MCP tools but does not show them to the model until the model calls
`load_tools` with that service's name, and it hides them again when the turn
ends. The six MemoryWhale tools are therefore absent from a turn until
`load_tools` is called with `memorywhale`. See
[On-demand tool loading](#on-demand-tool-loading).

The cold SDK import race reproduced on 0.1.8 did not occur on this source: six
cold starts without [`launch.py`](launch.py) each registered all six tools. The
launcher is no longer required on this source and remains harmless. The
recorded verification still runs through it. No Waku source patch is required.

## Requirements

- Matching MemoryWhale helpers, with an explicitly selected local store.
- Python 3.11+ and Waku in a virtual environment, not a global installation.
  The MCP SDK is now one of Waku's default dependencies. For the exact tested
  source, install in that environment:

  ```bash
  python -m pip install 'waku-agent @ git+https://github.com/ShenSeanChen/waku-agent.git@9d8a8529ec07fe72bbb76b4ba0e886d820d9d825' 'mcp==2.3.0'
  ```

- Your existing Waku model setup for normal conversational use. The isolated
  verification does not need a provider account, API key, OAuth, or browser.
- Tested locally on macOS arm64. Other platforms and gateways remain unverified.

Waku Memory is a separate hosted product. **Do not run `waku connect
waku-memory` for this integration**: it is not the local MemoryWhale server.

## Setup

Waku reads MCP configuration from **`$WAKU_HOME/mcp.json`**. If `WAKU_HOME` is
unset, its default is **`.waku` relative to the launch directory**, not
necessarily `~/.waku`. Choose the intended home before editing configuration.

Add the following entry to the existing `servers` array; preserve other
servers and unrelated client settings. Unlike some clients, this contract uses
an **array**, not an object keyed by server name:

```json
{
  "servers": [
    {
      "name": "memorywhale",
      "command": "/absolute/path/to/mw-mcp",
      "args": [],
      "env": {
        "MEMORYWHALE_DATA_DIR": "/absolute/path/to/explicitly-selected-store"
      }
    }
  ]
}
```

Replace both placeholders with reviewed paths. For the first test use a new
synthetic store, not normal terminal history. Keep store selection in the server
`env`, not just in a setup shell. The name must be unique; changing it changes
the `memorywhale_*` tool prefix used by the guidance.

Start Waku the way you normally do. On Waku 0.1.8 a cold start could lose the
MCP tools to an import race; if you see that, launch through the bootstrap with
the virtual environment's Python, passing ordinary Waku arguments:

```bash
python /path/to/MemWhale/integrations/waku/launch.py
```

This launcher does not edit configuration, select a model, start an OAuth flow,
or replace the bridge. Waku retains its normal `.env` and provider behavior in
regular use; this is not an isolation wrapper. Restart the process after MCP
configuration changes rather than assuming a live registry reload.

### On-demand tool loading

Waku shows the model one `load_tools` tool that names each connected service.
The MemoryWhale tools appear only after the model calls it with service
`memorywhale`, and only for the rest of that turn. Calling a MemoryWhale tool
before that returns an error telling the model to load the service first.

Nothing needs configuring for this. Name MemoryWhale in the request so the
model knows which service to load; the optional skill below tells it to. To
show every tool on every call instead, as Waku 0.1.8 did, start Waku with
`WAKU_TOOLS_ON_DEMAND=0`. That setting applies to all connected services and
makes every request larger.

### Optional guidance

Copy the reviewed `skills/memorywhale-debugging/` directory into an **unused**
`$WAKU_HOME/skills/memorywhale-debugging/` directory. Do not overwrite an existing
skill or native persona. Waku scans those `SKILL.md` files and matches keywords;
“MemoryWhale debugging” is an intentional trigger. The skill is prompt guidance,
not a write-authorization or confidentiality enforcement mechanism.

## Verify

The repeatable check uses real Waku code and real local `mw-mcp` processes with
scripted model responses. It creates a new test home/store and never deletes
runtime data. From the MemoryWhale root, in the isolated environment containing
the pinned Waku source install and MCP extra:

```bash
python scripts/verify-waku-mcp.py \
  --waku-source /path/to/pinned-waku-checkout \
  --bin-dir /absolute/path/to/memorywhale-binaries \
  --scratch "$PWD/.verification-waku/check-1"
```

The checkout must be the pinned, unmodified revision. The scratch directory
must not already exist; retain failed attempts rather than overwriting them.
The helper directory must contain matching `mw` and `mw-mcp` binaries.

Expected evidence:
- All six prefixed tools are registered by Waku's actual registry.
- The native loop calls `load_tools`, then `memorywhale_remember`, on an
  explicit synthetic request.
- A fresh process retrieves a CLI-seeded, approved synthetic note.
- The agent-written proposal persists but remains hidden until normal review.
- Removing only the test MCP entry leaves Waku working and both stores intact.

Normal user configuration and credentials are not read by this fixture. Its
child environment is sealed, `.env` traversal stops at a synthetic empty file,
and Python network connections are refused. It does not run web-search,
calendar, Apple automation, experimental delegation, or browser tools.

## Available capabilities

| Capability | Available |
| --- | --- |
| MCP memory access | Yes, verified native application/loop; tools load on demand |
| Automatic execution capture | No; Waku runs no terminal commands of its own. See [Why there is no capture](#why-there-is-no-capture) |
| Knowledge import | Yes; `mw knowledge import /path/to/.waku` proposes statements from what you wrote to Waku and from its saved facts, for review. See [knowledge memory](../../docs/reference/knowledge.md) |
| Memory-use guidance | Optional skill; discovery and bounded trigger cases verified |

After `load_tools`, tools appear as `memorywhale_recent_errors`, `memorywhale_search_memory`,
`memorywhale_get_context`, `memorywhale_remember`,
`memorywhale_similar_failures`, and `memorywhale_stats`.

### Why there is no capture

Checked in Waku source `9d8a8529` (0.1.19):

- Waku has no shell tool. Its own tools are notes, calendar, search, messages,
  and the tools of connected MCP servers. There is no command, exit code, or
  error output to record.
- The one path that runs commands is the experimental `delegate_task`, off
  unless `WAKU_EXPERIMENTAL=1`, which hands a coding job to the separate
  [Pi coding agent](../pi/README.md). Those commands are Pi's. To record them,
  install the [MemoryWhale Pi extension](../pi/README.md#capture-pis-commands)
  where Pi runs; whether Waku's delegated Pi loads it was not tested.
- Waku's plugin hooks cannot carry capture. They run before a tool call and
  after the reply, not after a tool call, so no result reaches them, and they
  can only call a tool on the plugin's own MCP server, not run a program.

Waku's trace files record each tool call. MemoryWhale does not import them:
they are calendar, note, and search calls, not debugging evidence.

**Approval and privacy:** by default, agent-written MemoryWhale notes await
approval in its normal TUI review pane. A save acknowledgement does not mean
immediate search visibility or verification of the explanation. Do not disable
review to make a test pass. No new `agent:waku` capture/provenance label or
`mw integrate waku` installer is introduced.

The server has the launching OS user's authority, and results can enter Waku's
model context and local chat/traces. Local stdio is not proof of offline model
inference. Registering tools exposes the note-writing tool too; neither the
skill nor the launcher adds a permission gate. Review the
[MemoryWhale trust model](../../docs/reference/mcp.md#trust-model).

## Example prompt

> MemoryWhale debugging: search for this exact compiler error in the selected
> project. Summarize relevant recorded evidence and distinguish observations
> from hypotheses. Do not save a note unless I explicitly ask.

For a deliberate write, ask to save a specific debugging lesson to
**MemoryWhale**, rather than using an ambiguous native Waku memory request.

## Troubleshooting

- If the model says it has no MemoryWhale tools, check whether it called
  `load_tools` with `memorywhale`. The tools are hidden until it does, in every
  turn. Name MemoryWhale in the request, install the optional skill, or start
  Waku with `WAKU_TOOLS_ON_DEMAND=0`.
- A “missing mcp” message can also follow an SDK import failure. Verify the SDK
  is installed in the same interpreter. On Waku 0.1.8, use `launch.py` for the
  observed cold-import race; do not patch Waku or downgrade below its declared
  SDK requirement to hide the problem.
- Confirm the actual `WAKU_HOME`, JSON array shape, unique server name, executable
  path, and the store environment. A failed connection may leave Waku running
  without the memory tools; successful startup alone is insufficient.
- A saved agent note may be pending review. Inspect it using MemoryWhale's
  normal review interface; do not infer failed persistence from empty search.
- Skill matching is keyword-based, not proof a live model follows the guidance.
- Direct application restart was tested. Long-lived dashboard reconnection,
  graceful cleanup under every bridge failure, and hosted-provider behavior
  remain separate checks.

## Uninstall

Remove only the `memorywhale` entry from the chosen home's `servers` array and
restart Waku. Remove the optional skill only if it is the unmodified copy you
installed. Stop using the bootstrap launcher if no longer needed.

Do not delete `$WAKU_HOME`, `state.db`, chat/traces, or the MemoryWhale database.
Disconnecting one server does not require removing unrelated MCP servers or
changing Waku's own memory backend.
