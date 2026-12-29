# MemoryWhale native Codewhale bundle

Development bundle version 0.1.0 for Codewhale's declarative Agent Plugins
format. It contributes one stdio MCP server, the `memorywhale-evidence` skill,
and explicit check/recall guidance commands. It contains **no capture hook,
automatic recall hook, native-code extension, or provider credentials**.

Use the [setup and removal guide](../README.md). This directory is a complete
source bundle; it is not an already-published marketplace package or something
installed automatically by `cargo install`.

## Store and process boundary

Set an absolute `MEMORYWHALE_DATA_DIR` in the environment that starts Codewhale.
The plugin declares the exact `${MEMORYWHALE_DATA_DIR}` source mapping. Its
reviewed shell entrypoint refuses a missing, empty, or relative selection
instead of silently opening the default store. `mw-mcp` must already be on
Codewhale's trusted PATH; nothing is downloaded by this bundle.

The MCP child has the host user's OS authority; plugin trust is not a sandbox.
The mapped store may contain sensitive records, and selected results can reach
the model provider. Test first with a disposable synthetic store and no other
private data sources in the client profile. Keep Codewhale preference memory
separate from MemoryWhale debugging evidence.

## Trust and scope

Review the full bundle and the exact content/capability receipt shown by the
host. Trust stages the reviewed bytes; enablement is a separate action.
Disable or revoke through the native plugin manager. Preserve existing bundles
and configuration; new user plugin-state directories must be owner-only
(0700 on Unix), as required by Codewhale's trust-state guard.

The commands and skill are guidance, not an approval bypass or a hard policy
engine. MCP tool approval remains owned by Codewhale. Updating bundle contents
requires another host review; do not reuse an old receipt.

## Inspecting retrieved evidence

`search_memory` returns one text content block to preserve clients that read
`content[0].text`, including Rho's project sidebar. Each hit starts with its
source ID, recorded client, repository label, captured command outcome,
verification state, and score. A passing command alone does not verify a fix.
The `client` field shows `unknown` when the record has no client. The separate
`agent` label follows MemWhale's usual convention and shows `terminal` for
manual or unattributed records.

Codewhale's live MCP tool card previews up to 200 display columns per text
block. When command evidence is too long to fit beside the header, expand the
result to see the snippet on the next line (up to 172 columns). Captured
terminal controls are escaped. These display limits come from source
inspection. The offline checks below exercise the MCP response.

## Verification

The [historical verification record](../VERIFICATION.md) covers an earlier
revision of the bundle. To check the current revision offline, run these
commands from the repository root.

```bash
cargo build --locked -p memorywhale-cli --bins
python3 scripts/test-codewhale-plugin.py --bin-dir target/debug
```

These offline checks validate bundle assets, shell parsing, explicit store
selection, and the preview and sidebar text returned by a local MCP server.
They do not verify the current bundle in Codewhale's native UI.
