# MemoryWhale integrations

Integrations are thin adapters between external tools and MemoryWhale's public
interfaces. They do not define the core product: capture, memory, and retrieval
remain client-neutral.

The development branch includes [portable setup and local skills](../docs/reference/portable-integrations.md):
owned MCP configuration for Codex/Cursor, plus explicit local skill installation
for Rho/Codex/Cursor. Rho's live memory-and-style test is recorded separately from
configuration-only tests for the other clients. These additions ship in 0.11.0.

## Capability definitions

For a focused example of combining memory access with optional presentation
guidance, see [response-style skills](../docs/guides/response-style-skills.md).
The guide separates verified local fixture checks from pending live Claude
Code verification; it does not install skills into MemoryWhale itself.

- **Context export:** a person can paste output from `mw context` into any tool.
- **MCP memory access:** the client can read and explicitly write local memory
  through the `mw-mcp` stdio server.
- **Automatic execution capture:** a verified client mechanism records commands
  or tool results without wrapping each command manually.
- **Memory-use guidance:** a rule, skill, or documented instruction tells the
  client when to consult or update MemoryWhale.

MCP memory access is not automatic execution capture. Unless the matrix says
otherwise, commands run by a client are recorded only through normal terminal
capture or an explicitly installed hook.

## Capability matrix

The values below describe files in this repository, not assumed client
features.

| Client | MCP memory access | Auto-capture | Guidance | Setup |
| --- | --- | --- | --- | --- |
| Any stdio MCP client | Yes | No | Client-specific | [Generic MCP](generic-mcp/README.md) |
| Claude Code | Yes | Yes, optional capture hooks | Yes, optional skill | [Guide](claude-code/README.md) |
| CLIProxyAPI | No; model-provider proxy | No | No; configure in the agent | [Guide](cliproxyapi/README.md) |
| Claude Desktop | Yes | No | No | [Guide](claude-desktop/README.md) |
| ChatGPT (chat) | No | No | No | [Import from a data export](chatgpt/README.md) |
| Claude (chat) | No | No | No | [Import from a data export](claude-chat/README.md) |
| Cline | Yes | No | Yes | [Guide](cline/README.md) |
| Codewhale | Yes | Separate opt-in bundle; Codewhale 0.10.1+ in Full Access mode | Yes, via plugin guidance / roles | [Guide](codewhale/README.md) |
| Waku Agent | Yes, tools load on demand | No | Optional debugging skill | [Guide](waku/README.md) |
| Codex CLI | Yes | Yes, opt-in hook (`mw integrate codex --capture`); exit codes unknown | Yes | [Guide](codex/README.md) |
| Continue | Yes | No | Yes | [Guide](continue/README.md) |
| CrowClaw | Yes | No | Yes | [Guide](crowclaw/README.md) |
| Cursor | Yes | Opt-in development adapter; fixture-tested, live verification pending | Yes | [Guide](cursor/README.md) |
| Gemini CLI | Yes (`mw integrate gemini`) | Yes, opt-in hook (`mw integrate gemini --capture`), with exit codes | Yes | [Guide](gemini-cli/README.md) |
| Goose | Yes | No | Yes | [Guide](goose/README.md) |
| Hermes Agent | Yes | No | Example prompt | [Guide](hermes/README.md) |
| Jan Desktop | Yes | No | No | [Guide](jan/README.md) |
| Kiro | Configuration from Kiro's docs; not yet run in Kiro | Opt-in hook; unverified, exit codes unknown | No | [Guide](kiro/README.md) |
| Kimi Code CLI | Transport/configuration verified; native client call pending | No | Optional skill asset-checked; native loading pending | [Guide](kimi-code/README.md) |
| Mistral Vibe | Transport/configuration verified; native client call pending | No | Optional skill asset-checked; native loading pending | [Guide](vibe/README.md) |
| OpenClaw | Yes | No | Yes | [Guide](openclaw/README.md) |
| OpenHands SDK | Native SDK discovery and dispatch verified offline (scripted model); real-model run and container/remote pending | No | Example prompt | [Guide](openhands/README.md) |
| OpenCode | Yes | No | Example prompt | [Guide](opencode/README.md) |
| OpenRouter | No; hosted model gateway | No | No; configure in the agent | [Guide](openrouter/README.md) |
| Pi coding agent | Yes (`mw integrate pi`) | Yes, opt-in extension (`mw integrate pi --capture`), with exit codes | No | [Guide](pi/README.md) |
| pstack (skill stack) | Through the agent's MCP config; playbook calls checked on a synthetic store | No | Source playbook for `why` and `recall`; loading in pstack pending | [Guide](pstack/README.md) |
| Pullfrog | No; PR workflow only | No | No | [Guide](pullfrog/README.md) |
| Qwen Code | Transport/configuration verified; native client call pending | No | Optional `QWEN.md` guidance; native loading pending | [Guide](qwen-code/README.md) |
| Second-Opinion | No; GitHub Action review only | No | No | [Guide](second-opinion/README.md) |
| Rho | Yes | Yes, optional capture hook | Yes, optional skill | [Guide](rho/README.md) |
| VS Code / GitHub Copilot | Yes | No | Yes | [Guide](vscode/README.md) |
| Windsurf | Yes | No | Yes | [Guide](windsurf/README.md) |
| Zed | Yes | No | Yes | [Guide](zed/README.md) |
| Neovim plugin | No; uses the CLI directly | No | Commands only | [Guide](neovim/README.md) |

Every tool can still use context export:

```bash
mw context --last-error
```

## MCP interface

`mw-mcp` exposes six tools over newline-delimited JSON-RPC 2.0 on stdio:

- `recent_errors`
- `search_memory`
- `get_context`
- `remember`
- `similar_failures`
- `stats`

- **Cursor** → [`cursor/`](cursor/README.md)
- **VS Code / GitHub Copilot** (agent mode) → [`vscode/`](vscode/README.md)
- **Windsurf** → [`windsurf/`](windsurf/README.md)
- **Zed** → [`zed/`](zed/README.md)
- **Codex CLI** → [`codex/`](codex/README.md)
- **OpenClaw** → [`openclaw/`](openclaw/README.md)
- **Any other MCP client** (Cline, Continue, …) — add a stdio server whose
  command is `mw-mcp` (no arguments). It honours `MEMORYWHALE_DATA_DIR` like the
  rest of the CLI.

The [MCP reference](../docs/reference/mcp.md) is authoritative for parameters,
responses, and the [local stdio trust model](../docs/reference/mcp.md#trust-model).
A transport-level check is:

```bash
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}' | mw-mcp
```

## Automatic capture

MCP lets a client retrieve and explicitly save memory. Capture hooks record
observed execution and are separate from MCP. Both the hook and the shared
[`SKILL.md`](../crates/mw-cli/integrate/SKILL.md) require explicit installation
and neither is needed for ordinary terminal capture.

Claude Code and Rho capture hooks spawn `mw-remember --from-hook claude`
or `mw-remember --from-hook rho`. That binary reads the named client's
hook JSON from stdin and records matching bash/powershell calls when command
text is present. Failed or unavailable Rho calls without command text are
still recorded with status and failure metadata under a sentinel command,
without inventing a shell command or exit code.

## Adding or updating an integration

For an example of evaluating a client before adding a support claim, see the
[Antigravity CLI compatibility assessment](../docs/research/antigravity-cli.md).
It records documentation discrepancies and pending live validation; it is not
an installed or verified Antigravity adapter.

Every guide under this directory follows the same eight headings, in this
order:

1. Status
2. Requirements
3. Setup
4. Verify
5. Available capabilities
6. Example prompt
7. Troubleshooting
8. Uninstall

Copy [`TEMPLATE.md`](TEMPLATE.md). Keep those headings even when a section is
not applicable. Put client-specific detail in subsections, not extra required
top-level headings. Verify the current client configuration from an
authoritative source, declare capabilities from repository evidence, and keep
client-specific behavior out of MemoryWhale core.

The GitHub [integration request](../.github/ISSUE_TEMPLATE/integration_request.md)
template points at the same standard.
