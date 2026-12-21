# Rho + MemoryWhale

[Rho](https://github.com/matthewyjiang/rho) can use MemoryWhale in three
independent ways: `mw-mcp` provides native memory tools, an `after_tool_use`
hook records bash and powershell calls when the payload includes them, and a
skill teaches Rho when to search or save debugging memory.

Rho is a separate open-source coding-agent project that MemoryWhale's maintainer
actively uses and contributes to. That hands-on experience led to
MemoryWhale's dedicated Rho integration, which supports MCP memory access,
optional command-capture hooks, and memory-use guidance through a Rho skill.

## Status

Verified against Rho's [hooks](https://matthewyjiang.github.io/rho/hooks),
[skills](https://matthewyjiang.github.io/rho/skills), and
[MCP](https://matthewyjiang.github.io/rho/integrations/mcp) documentation.
The hook and skill are optional repository-provided components.

Native **Rho 2.10.0** was checked on **September 12, 2026** with fresh/resumed
retrieval, skill loading, execution/denial capture, and an unsaved interactive
session. See the [versioned verification report](../../docs/research/rho-2.10-compatibility.md)
and live-derived regression fixtures. The run-timeout case exposed a delivery
gap; this is not a claim of complete cancellation capture.

- `rho mcp list` lists configured MCP servers
- `rho mcp show memorywhale` shows the MemoryWhale entry
- `/hooks` in the TUI reloads hooks and prints the spawn contract

## Requirements

- MemoryWhale installed with `mw-mcp` and `mw-remember` on `PATH`.
- Rho installed on Linux, macOS, or Windows.
- A local checkout of this repository to copy the skill (only for manual
  setup; `mw integrate rho` needs no checkout).

## Setup

For the normal user profile (`~/.rho`), with MemoryWhale installed:

```bash
mw integrate rho
```

That installs the skill into `~/.rho/`, points the
MemoryWhale hook in `hooks.toml` at `mw-remember --from-hook rho`, and registers
`mw-mcp` in `config.toml`. Restart Rho afterward. To undo:
`mw integrate rho --revert`.

For a custom `RHO_HOME` on Rho 2.10.0, use the manual setup below and its
project-local skill path. The legacy installer writes a skill inside its selected
profile directory, which Rho may not discover; its custom-profile warning is not
a claim of successful runtime skill loading. It does not silently redirect
that write into your global HOME or a project.

Stdio is the default. To point Rho at `mw-serve`'s `POST /mcp` endpoint
instead (Rho 2.2.0+ `streamable_http` transport; one JSON-RPC object per
POST, not SSE):

```bash
mw integrate rho --http
# remote Jetson, token from the server:
mw integrate rho --http http://192.168.1.42:7071/mcp --token "$(ssh jetson mw-serve --lan --print-token)"
```

Loopback HTTP needs no token. Pass `--token` if the loopback server itself
was started with a token. A LAN `http://` URL sets `allow_insecure_http =
true` and `headers_from_env = { Authorization = "MEMORYWHALE_AUTHORIZATION" }`.
The raw token is stored as `Bearer …` in `mcp-authorization` under the
MemoryWhale data directory, not in `config.toml`. That directory is
`$MEMORYWHALE_DATA_DIR` when set, otherwise the platform default
(`~/.local/share/MemoryWhale/` on Linux, `~/Library/Application
Support/MemoryWhale/` on macOS). The installer prints the export line with
the resolved path. For a manual export when the variable is set:

```bash
export MEMORYWHALE_AUTHORIZATION="$(tr -d '\n' < "$MEMORYWHALE_DATA_DIR/mcp-authorization")"
```

The skill lives in `crates/mw-cli/integrate/` so it ships inside the published
package. Capture uses the `mw-remember` binary, not a copied script.

With Rho 2.10.0, do not assume a custom `RHO_HOME` relocates loose user skills.
Project `.agents/skills/memorywhale/SKILL.md` was verified separately. Check
actual skill discovery after installing into a custom profile.

### Manual setup

If you prefer to install by hand from a repository checkout, run the file-copy
commands below from the MemoryWhale repository root.

#### Connect the MCP server

Add the server to `$RHO_DIR/config.toml`. Rho requires `transport`:

```bash
RHO_DIR="${RHO_HOME:-$HOME/.rho}"
```

```toml
[mcp.servers.memorywhale]
transport = "stdio"
command = "mw-mcp"
```

For a non-default store, add the environment:

```toml
[mcp.servers.memorywhale]
transport = "stdio"
command = "mw-mcp"
env = { MEMORYWHALE_DATA_DIR = "/path/to/store" }
```

If `mw-mcp` is not on the `PATH` Rho sees, use its absolute path as `command`.
This gives Rho the six MemoryWhale tools: `recent_errors`, `search_memory`,
`get_context`, `remember`, `similar_failures`, and `stats`.

An explicit `rho --config` file replaces `~/.rho/config.toml` for that run.
`mw integrate rho` only edits the default user file.

#### Install the capture hook

Add this block to `$RHO_DIR/hooks.toml`. Hook policy lives in that file, not in
`config.toml`. Use the absolute path to `mw-remember`
(`command -v mw-remember`):

```toml
version = 1

[[hook]]
id = "memorywhale-record"
on = "after_tool_use"
tools = ["bash", "powershell"]
command = ["/home/you/.cargo/bin/mw-remember", "--from-hook", "rho"]
timeout = "15s"
env = ["MEMORYWHALE_DATA_DIR"]
```

Rho runs hook programs as argv, not as a shell string. If `hooks.toml` already
has other `[[hook]]` entries, append this one. Do not use `before_tool_use`
for capture: that event is fail-closed, so a broken hook would deny the tool
call.

For a custom store, start Rho with `MEMORYWHALE_DATA_DIR` set and explicitly
allow it through the hook environment as above; separately set the MCP server's
`env` to the same location. A variable in an unrelated terminal or in only the
MCP configuration does not configure the capture subprocess.

#### Install the skill

```bash
mkdir -p .agents/skills/memorywhale
cp -n crates/mw-cli/integrate/SKILL.md .agents/skills/memorywhale/SKILL.md
```

This project-local path was verified with a custom Rho profile. If a skill file
already exists, `cp -n` leaves it unchanged: inspect it rather than assuming it
was updated. The directory name must match the skill `name`.

Personal alternatives are `~/.rho/skills/memorywhale/` and the shared
`~/.agents/skills/memorywhale/`; these are HOME-based and affect more than one
profile/project. Existing personal or built-in skills may take precedence over
a project copy. Verify the selected source with the client.

### Rho UI over SSH

For a Rho UI session, install MemoryWhale and run `mw integrate rho` on each
remote host. The Rho daemon starts `mw-mcp` on the selected host, so the MCP
command should be the absolute `mw-mcp` path if the daemon's non-interactive
`PATH` differs from your shell. Do not add an SSH wrapper around `mw-mcp`; Rho
already owns the SSH connection.

Set `MW_MACHINE` in the host's `mw-mcp` environment when the hostname is not
stable or does not match the Rho UI machine label. Set
`MEMORYWHALE_EXPECT_MACHINE` or launch with `--expect-machine` to reject a
wrong-host daemon before it opens or creates a database. The CLI flag wins over
the environment variable.

Stdio MCP can request the Rho session's single `file://` root after initialize
and use it as the default `project_path`. A zero-, multiple-, or invalid-root
workspace blocks memory calls until the client supplies one valid root. The current HTTP MCP
transport has no roots session, so HTTP deployments must provide
`project_path` explicitly.

Databases, MCP credentials, and Rho secrets remain on their original hosts.
MemoryWhale does not copy stores or credentials across hosts.

Call `stats` after connecting and display `machine`, `machine_source`,
`workspace`, and `db`. Request:

```json
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"stats","arguments":{}}}
```

Response (`result.content[0].text` is a JSON string; values are illustrative;
keys are alphabetical in the actual payload):

```json
{"jsonrpc":"2.0","id":7,"result":{"content":[{"type":"text","text":"{\"db\":\"/home/you/.local/share/MemoryWhale/memorywhale.sqlite3\",\"errors\":1,\"hostname\":\"build-a\",\"latest\":\"2026-12-14T09:31:00Z\",\"machine\":\"build-a\",\"machine_source\":\"env\",\"memories\":12,\"recall\":{\"followed\":2,\"hints_shown\":3,\"warned_then_passed\":0,\"warnings\":0,\"worked\":1},\"scope\":{\"database\":\"/home/you/.local/share/MemoryWhale/memorywhale.sqlite3\",\"machine\":\"build-a\",\"workspace\":\"/srv/app\"},\"workspace\":\"/srv/app\",\"workspace_error\":null,\"workspace_source\":\"roots\"}"}]}}
```

A disconnect or a different machine/database is wrong-scope and must be
displayed as unavailable rather than as memory from the selected host. These
are Rho UI responsibilities: never query the laptop's local `mw-mcp` after the
selected host becomes unreachable.

The automated regression in `crates/mw-cli/tests/mcp_server.rs` is
**simulated**: it uses two local data directories with the same project path
and distinct memories. `two_isolated_homes_do_not_cross_return_search_results`
covers explicit `project_path`, Roots-based scope, disconnecting, reconnecting,
and switching hosts; it does not drive a live Rho UI or a real SSH connection.
Verification status:

| Check | Status |
| --- | --- |
| Automated two-home disconnect/reconnect/switch regression (simulated) | Passed |
| Live Rho UI SSH verification | Not performed (pending) |

To verify live:

1. On two hosts, create the same project path and run `mw integrate rho`.
2. On each host, set a distinct `MW_MACHINE` and send the `stats` request
   above. Confirm `machine`, `db`, and `workspace` match that host.
3. Connect Rho UI to host A, search for a memory unique to A, then disconnect.
   Confirm the UI marks memory unavailable and shows no host B or laptop
   results.
4. Connect to host B, repeat, then reconnect to A and confirm the scope changes
   back with A's database.

## Verify

```bash
RHO_DIR="${RHO_HOME:-$HOME/.rho}"
command -v mw-mcp
command -v mw-remember
rho mcp list
rho mcp show memorywhale
```

In Rho, run `/mcp` and confirm `memorywhale` is listed, and `/skills` for the
skill. `/hooks` should show `user:memorywhale-record` as active.

## Available capabilities

| Capability | Available |
| --- | --- |
| MCP memory access | Yes |
| Automatic execution capture | Yes, optional `after_tool_use` hook for bash and powershell |
| Memory-use guidance | Yes, optional skill |

### How to use

The MCP server lets Rho read prior failures and explicitly save lessons. The
skill prompts Rho to consult those tools when a failure may have happened
before and to save the reason a fix worked. The hook independently records
bash and powershell tool calls when the event payload includes command text.

The skill falls back to `mw context`, `mw search`, and `mw remember` when the
MCP server is not connected, so each component can be installed separately.

### Rho UI composer commands

Install the updated `mw`, `mw-mcp` and `mw-remember` together on the machine
running the session. Run `mw integrate rho` there and reopen the session.
In a client with [MCP prompt support](https://matthewyjiang.github.io/rho-ui/guide/commands),
type `/mcp:memorywhale:` and check that five commands appear.

```text
/mcp:memorywhale:search missing SDK
/mcp:memorywhale:recall demo
/mcp:memorywhale:save project:demo decision: use the system SDK
/mcp:memorywhale:handoff demo
/mcp:memorywhale:failure project=demo error=E0308
```

Search and recall ask the agent to use the existing search and context tools.
Save asks it to show the proposed text and wait for confirmation in another
turn. Expanding a prompt never writes a note. Confirmation is an instruction
to the agent. Keep tool approvals enabled if you need client-enforced consent.

For a local smoke test, save two sample notes in a test store, then inspect
the handoff before sharing it with a model.

```sh
mw remember "project:demo todo: check the SDK version"
mw remember "project:demo E0308 fix: parse the field before passing it to the API"
mw preview get_context '{"project":"demo","handoff":true}'
mw preview similar_failures '{"project":"demo","error_text":"E0308"}'
```

Run the handoff and failure prompts above against the same store. Check that
the note IDs match the previews. Cancel a save prompt and verify the note
count stays unchanged. A handoff includes up to three distinct active,
approved notes per section, newest first, with a 240-character excerpt.
Use the exact leading tag `project:demo ` followed by `decision:`, `todo:`
or a lesson. Retire completed TODOs. A failed command never creates a TODO.

An absolute working directory also works for handoff and failure lookup.
It matches that exact directory, excluding subdirectories. On handoff, a
recorded nonzero exit from the latest Rho command there triggers a lookup
if both command and error are available. The observer hook cannot display
a response. During a session the skill asks Rho to call `similar_failures`
after a failure. If the agent lacks the error, supply it in the failure prompt.
For a multiline error use the tool directly with `error_text` and `project`.

Project lookup returns up to three matches. It checks approved `fix:` notes
for the salient error line, then looks for matching failures followed by a
successful retry of the same command in the same directory within the
latest 2,000 candidate runs. A passing retry does not establish the cause.
No suggested command runs during lookup.

### Review memory before inserting it into a conversation

[reviewMemory](review.mjs) is a local Node controller for a trusted host with
`mw` installed. It previews **only the first page** of the active workspace,
up to ten snippets. It runs this request as separate arguments without a shell:

```sh
mw preview search_memory '{"project_path":"/work/demo","view":"sidebar","query":"","page":0}'
```

Example stdout (ranking details omitted):

```json
{"page":0,"items":[{"id":"note:7","snippet":"Use SDK 8"},{"id":"note:9","snippet":"Other work"}],"has_more":false}
```

**Rho UI wiring required.** Supply the current trusted workspace path and a
delivery callback bound to one conversation. Keep this in the local host,
outside the model. Render snippets as untrusted plain text with checked boxes.
Display the exact `review.text` again after every edit. Do not log previews,
child process output or delivery arguments.

```js
const review = await reviewMemory(getActiveWorkspace, insertIntoConversation)
renderCheckboxes(review.items)
review.include('note:9', false) // on uncheck
renderPlainText(review.text)    // [{"id":"note:7","snippet":"Use SDK 8"}]
// Only on the user's confirmation:
const inserted = await review.confirm()
```

The callback receives that exact string once. It should throw or return false
if insertion fails. Only IDs and shown snippets enter the payload. The full
record, ranking, other pages and unchecked items stay out. Before insertion
the controller runs the same preview again. A change in visible IDs, order
or snippets invalidates the review. Changes outside those displayed fields
are not compared. This is a final visibility check, not a database lock.

Disable confirmation for empty selections. Clear the display and call
`review.cancel()` on close, cancellation, conversation or workspace changes,
and after 60 seconds. The controller also checks its deadline and workspace
on access and after revalidation. Start a new review after expiration, a
failed check or an uncertain delivery. Never retry automatically.

With Node 24, run `MW_BIN=target/debug/mw node --test integrations/rho/review.test.mjs`.
The local CLI test uses temporary SQLite records to check project isolation,
hidden notes and edits. Other tests simulate UI events and capture the callback
payload. No live Rho UI or model is involved.

### Project sidebar (MemWhale API and mock only)

A panel can browse the current workspace without sending a chat message.
Call MCP directly with the absolute project directory **on the server**.
For example, send this request with an active root containing /work/demo:

```json
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"search_memory","arguments":{"project_path":"/work/demo","view":"sidebar","query":"SDK","page":0}}}
```

Example after decoding the JSON string in `result.content[0].text`:

```json
{
  "page": 0,
  "has_more": false,
  "items": [{
    "id": "note:42",
    "source": "note",
    "date": "2026-11-01T00:00:00+00:00",
    "snippet": "Use the system SDK",
    "detail": { "agent": "rho", "reasons": ["matched SDK"] }
  }]
}
```

Use an empty query to browse. Pages start at zero and contain up to ten
ranked hits from the top 100. Stop when `has_more` is false. Each call ranks
again, so changes to memory can move rows between pages. The snippet uses
the first non-empty line (up to 160 characters). Expansion shows the agent
and ranking reasons locally, without fetching the full record.

**Changes needed in Rho UI:** Wire [the mock controller](sidebar.mjs) to a
panel and a direct MCP client returning the tool result. Call `setProject`
immediately on workspace changes (null on close), render its cleared state
before awaiting the request, and render again on completion. Bind search,
previous/next and row toggles to the controller. Render memory as plain text.
Show an empty state for no matches and a retry action for unavailable tools.
Keep the composer, conversation and model context untouched.

Run `node --test integrations/rho/sidebar.test.mjs` from the repository root.
This simulates paging, expansion, empty results, failures and out-of-order
project switches. It does not exercise a live Rho UI.

### Pick cross-agent excerpts for a Rho handoff

Use [createHandoff](handoff.mjs) with the same direct MCP client as the sidebar.
The Claude-to-Rho walkthrough in [#249](https://github.com/wuisabel-gif/MemWhale/issues/249)
retrieves a previous failure and fix. Here a person first chooses which excerpts to
bring into a conversation. The picker does not send a message or save a note.

```js
const picker = createHandoff(callTool)
await picker.search('/work/demo', 'SDK', 'claude') // or 'codex', 'cursor', or omit for all
// Render picker.items as plain text. Only check an ID on a user action.
picker.select('command:42', true)
const preview = picker.selected('/work/demo') // pass the current project from the UI
```

The first request's tools/call parameters and an example decoded response are:

```json
{"name":"search_memory","arguments":{"project_path":"/work/demo","view":"sidebar","query":"SDK","page":0,"agent":"claude"}}
```

```json
{"page":0,"has_more":false,"items":[{"id":"command:42","source":"command","date":"2026-11-01T00:00:00Z","snippet":"sdk install java","detail":{"agent":"claude","reasons":[]}}]}
```

The filter uses the existing producing-agent field on command records. It does
not infer an agent from a bookmark author or from text.
The picker groups identical displayed snippets in rank order across up to ten
pages. Equal first lines can come from different records. Each group shows all
its origins (agent, timestamp and source). Selecting a group includes these
origins and the displayed excerpt, never the full record or ranking reasons.
The example preview is:

```json
[{"id":"command:42","snippet":"sdk install java","origins":[{"agent":"claude","date":"2026-11-01T00:00:00Z","source":"command"}]}]
```

**Rho UI wiring required:** Show the producer filter, text, origins and unchecked
boxes. Call `select(id, false)` to deselect. A new search clears all choices.
Call `clear()` immediately on project or server changes, cancellation or close.
Discard old rendered rows and previews too. Keep results local. Show the exact
selected array for review, disable sharing for an empty array, and only insert
that reviewed array on explicit confirmation. Treat excerpts as untrusted text.
On error show a generic unavailable state.

Run `node --test integrations/rho/handoff.test.mjs` for mock checks. Set
`MW_MCP_BIN` to the built mw-mcp executable with Node 24 to include a local
stdio test using synthetic command records for three agents and two projects.
Neither test drives a live Rho UI.

### Save selected text (reference action, not a live Rho UI feature)

Use [previewSelection](selection.mjs) with a direct MCP client initialized
with `clientInfo.name` set to `rho`. The server records that name as the
agent author. The action uses the existing `remember` tool and respects its
capture, sanitization and approval settings.

**Rho UI wiring still required:** Add a selection action that passes only
the selected plain text and the absolute project path on the server. Show
the path read-only beside an editable plain-text preview. Keep both out of
logs. Bind the controls as follows:

```js
const preview = previewSelection(selectedText, activeProject, callTool)
// Display preview.project and preview.text. On each edit:
preview.edit(editor.value)
// Only on explicit confirmation, using the current workspace:
const saved = await preview.confirm(currentProject())
```

Call `preview.cancel()` instead on dismissal or workspace change. Disable
confirmation for blank text and lock controls once saving starts. Cancel
cannot undo a dispatched write. Treat `unconfirmed` as an uncertain outcome:
check memory before opening another preview. Each preview dispatches at most
once. Do not retry writes automatically, including at the transport layer.

Example MCP `tools/call` params after editing and confirming:

```json
{"name":"remember","arguments":{"text":"Use SDK 3.\nRestart after upgrading.","project_path":"/work/demo","cwd":"/work/demo"}}
```

Example tool result (the adapter returns the JSON-RPC `result`):

```json
{"content":[{"type":"text","text":"Saved as memory #42. Future search_memory/get_context calls (yours or a teammate's) will find it."}]}
```

Verify from the repository root with Node 24 and Rust:

```sh
cargo build -p memorywhale-cli --bin mw-mcp
MW_MCP_BIN=target/debug/mw-mcp node --test integrations/rho/selection.test.mjs
```

The interaction tests simulate a client. Setting `MW_MCP_BIN` also runs the
local stdio test against a temporary SQLite store. It checks for one edited
multiline note, the selected project and Rho attribution. Neither runs Rho UI.

### Automatic capture

`mw-remember --from-hook rho` receives Rho's hook JSON on standard input. It
matches `after_tool_use` for `bash` and `powershell`, then records command
text and working directory when the payload includes them. Tool-status notes
are not numeric process exit status.

Rho versions whose `after_tool_use` payload includes `payload.process`
(added in [matthewyjiang/rho#1395](https://github.com/matthewyjiang/rho/pull/1395))
report how the shell process exited:

```json
"process": { "exit_code": 101, "stdout": "…", "stderr": "error[E0308]: …" }
```

When it is present, the hook stores that exit code, stdout, and stderr as the
command run, so `recent_errors`, failure fingerprints, and "a later run fixed
it" resolution work the same as for terminal capture. Rho keeps the last bytes
of each stream past its field bound; such rows are tagged `output:tail` in
notes. `process` is `null` for a call that timed out, was cancelled, or never
started, and its `exit_code` is `null` when a signal ended the process; those
rows keep an unknown exit.

Older Rho payloads have no `process` field and are handled as below.

The observed Rho 2.10.0 schema-2 payload includes
`payload.capability.shell_command` and `working_directory`, plus tool status,
failure information, and duration. It does not provide a numeric process exit
code or a stdout field. The hook records failed or unavailable calls even without
command text, using a sentinel command (`[rho:after_tool_use]`) plus status and
failure metadata in notes and stderr so the event is kept without inventing a
shell command. The existing parser already reads the capability-based fields.
Successful calls with no command text are skipped so the store is not filled
with bare tool-name rows. Upstream truncation reported in `bounds` omits
affected fields and adds a marker instead of presenting shortened text as
complete evidence.

Use `mw search ... agent:rho` to inspect these records. On Rho versions
without `payload.process`, numeric-exit-based `recent_errors` and error counts
are not a complete inventory of failed Rho tool calls because the stored exit
code is unknown.

Commands run in an ordinary terminal are captured only through MemoryWhale's
normal terminal capture paths. MCP access alone is not automatic capture.

The Rho hook only records: Rho gets no recall notes or pre-run warnings. Use
`search_memory` or `mw context --last-error` to recall a past fix.

### How Rho sessions and MemoryWhale differ

Rho keeps its own saved session transcripts in `~/.rho/sessions/` and may
compact or summarize them. MemoryWhale stores durable evidence in its own
SQLite database at `<data_local>/MemoryWhale/memorywhale.sqlite3`. The two are
independent: compaction in Rho does not touch MemoryWhale data, and
MemoryWhale data survives Rho restarts and machine transfers. Use `mw agent`
or `mw context` to bridge a Rho session into MemoryWhale when you want the
evidence to outlive the current session.

### Limitations

`rho --no-save` only disables Rho conversation/prompt-history persistence.
The live test confirmed that an explicitly enabled MemoryWhale capture hook
still records commands. It is not a privacy or capture-off mode. To keep MCP
access without capture, remove only the MemoryWhale `after_tool_use` hook from
the selected hooks file and reload `/hooks` to verify removal. Existing memory
is not deleted. Full `mw integrate rho --revert` removes the broader integration.

- The bundled hook captures only bash and powershell.
- `before_tool_use` is not used, because a crash or timeout there denies the
  tool call.
- Rho 2.10.0 command text is available, but stdout and numeric exit-code fields
  are not. Do not infer an exit code from a human-readable failure message;
  newer Rho reports it in `payload.process`.
- A tested run timeout delivered `session_failed` without `after_tool_use` for
  the interrupted command. Do not assume all cancellation paths produce a row.
- User-level hooks and skills are local to the machine where they are installed.
- Guidance helps Rho choose when to use memory, but does not force a tool call
  on every failure.
- Secret redaction reduces accidental retention but is not a security boundary.

## Example prompt

> Use MemoryWhale to check whether I encountered a similar failure before.
> Explain the relevant saved evidence before suggesting a fix, then remember
> the root cause after it is verified.

## Troubleshooting

- Run `command -v mw-mcp` and `command -v mw-remember` in the environment that
  launches Rho. Use absolute binary paths if its `PATH` differs from your
  shell.
- Validate `$RHO_DIR/hooks.toml` and `$RHO_DIR/config.toml`. Unknown keys are a
  load error in both files.
- Run `rho mcp list` or `/mcp` inside Rho to inspect the `memorywhale` server.
- Run `/hooks` to confirm the MemoryWhale hook is active. A session that
  started without observational hooks needs a restart to pick a new one up.
- Run `/skills` to check skill discovery.
- Run `mw doctor` to verify the MemoryWhale database and data directory, and
  to see Rho MCP, hook, and skill status separately from MemoryWhale's own
  health. For a custom store, set `MEMORYWHALE_DATA_DIR` in the MCP server's
  `env` block **and** the capture hook's `env` allowlist, and export its matching
  value in the environment that starts Rho. Otherwise MCP and capture can use
  different stores. An unrelated terminal's environment is not sufficient.
- `RHO_HOME` selects configuration/state locations, but Rho 2.10.0 loose-skill
  discovery remains HOME/project-based. Inspect `/skills` rather than infer
  discovery from files existing under a custom home.

## Uninstall

```bash
mw integrate rho --revert
```

That removes the hook, skill, MemoryWhale entry from `hooks.toml`, and the
`[mcp.servers.memorywhale]` table from `config.toml`. It does not delete
MemoryWhale's database or any captured records.

Manual removal (if you installed by hand):

Delete `[mcp.servers.memorywhale]` from `$RHO_DIR/config.toml`. Delete the
`[[hook]]` block whose `id` is `memorywhale-record` from `$RHO_DIR/hooks.toml`,
preserving any other hooks. Remove only the skill copy you installed. For the
project-local example above, after reviewing that file:

```bash
rm -- .agents/skills/memorywhale/SKILL.md
rmdir -- .agents/skills/memorywhale
```

Restart Rho. Removing the integration does not delete MemoryWhale's database
or any captured records.
