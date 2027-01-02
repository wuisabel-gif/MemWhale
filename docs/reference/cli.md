# Privacy retention report

`mw retention report` is a read-only inventory of the local MemoryWhale store.
It reports session and command counts, retained byte totals, oldest/newest
timestamps, largest command outputs, pending agent notes, and project/agent
breakdowns. It also names the evidence a future purge could target. The
command is always a dry run and does not delete database rows or transcript
files; any future purge must use narrow selectors and explicit confirmation.

# CLI reference

## Portable client setup and optional skills

Cursor capture is a separate opt-in mode:
`mw integrate cursor --capture [--hooks-file <file>] [--dry-run|--check|--revert]`.
The helper accepts `mw-remember --from-hook cursor`. See the
[Cursor guide](../../integrations/cursor/README.md) for documented payload
coverage, unknown exit handling, and the pending live-client verification.

Codewhale capture uses a separate, optional native Codewhale capture plugin
which submits receipts to `mw-remember --from-hook codewhale` and requires
Codewhale 0.10.1 or later in Full Access mode, the only mode that sends
execution receipts. The base
Codewhale MCP plugin remains hook-free; MCP access alone does not enable
capture. There is no `mw integrate codewhale --capture` installer command.

The development branch adds `mw integrate codex|cursor|gemini|pi` with `--dry-run`,
`--check`, `--revert`, and optional `--config <file>` for owned MCP setup.
`mw integrate pi --capture` also installs the embedded Pi capture extension into
`~/.pi/agent/extensions/memorywhale.ts` (or `$PI_CODING_AGENT_DIR/extensions/`),
refusing to overwrite or remove user-modified files.
These are configuration checks, not proof of a running client connection.

`mw integrate rho|codex|cursor --skill <local SKILL.md>` installs only an
explicitly supplied local instruction skill. Supports `--dry-run`, `--check`,
`--revert`, and `--skills-dir <directory>`. See
[portable integrations](portable-integrations.md) for the separate Rho memory
setup, safe removal rules, discovery paths, and live Rho verification.
These additions ship in 0.11.0.

Released commands ship as prebuilt binaries (see the README's Install section). If
you're working from a source checkout instead, prefix any command with
`cargo run -p memorywhale-cli --bin <name> --` from the repo root, e.g.
`cargo run -p memorywhale-cli --bin mw -- --notes "…"`.

## Daily review and agent setup

### See what happened today

Run `mw recap` to group activity by working directory for the current local
calendar day. Use `mw recap --yesterday` for the preceding local date or
`mw recap --week` for today and the six previous dates. Add `--json` (alone or
with one date flag, in either order) to print a JSON object instead of the
headings: `start` and `end` (local `YYYY-MM-DD` dates), `timezone` (`"local"`),
and `folders`, an array sorted by folder name. Each folder entry has `folder`
(the working directory name, included in the output), `sessions`, `turns`,
`commands`, `failures`, `sources` and `tasks` (count maps). The JSON contains
counts only, never command arguments, output or conversation text. An empty
period returns the same shape with `folders: []`. It counts sessions started, recorded conversation turns,
commands and nonzero exits. Command counts are broken down by agent and by
common activities such as testing, building and version control. Task labels
are guesses from the program and subcommand. Older commands without an
agent are grouped with terminal commands. Folder names are visible, but the
report omits command arguments, conversation text and terminal output.

For a Markdown standup report, run `mw recap --markdown --yesterday > standup.md`.
Omit the date flag for today or use `--week` for the last seven local dates.
The report includes **folder paths** and activity counts. Review the paths
before sharing. Command arguments, terminal output and chat content are
excluded. Choose either `--markdown` or `--json`, never both.

Add `--project NAME` (in any position, with or without `--yesterday`, `--week`,
`--json`, or `--markdown`) to restrict the recap to one exact project name
before aggregating counts (an optional `project:` prefix such as
`--project project:demo` is accepted and normalized to `demo`). Matching is
exact, so `--project demo` does not include `demo-old`. Activity is mapped to a
project from existing metadata only:

- **Sessions**: explicit `sessions.project`, falling back to a `project:<name>`
  tag in `sessions.notes`, then `sessions.repository_name`.
- **Commands**: a `project:<name>` tag in `command_runs.notes`, falling back to
  `command_runs.repository_name`.
- **Agent turns**: counted when sessions and commands with project metadata
  in the same folder on the same local day identify exactly one project.
  Shared folders with conflicting labels and turns without a folder stay
  unassigned. Agent session IDs are independent of terminal session IDs.

Unassigned activity—records with no project metadata, and agent turns that do
not have an unambiguous folder and day match—is excluded when `--project` is set
and remains included in unfiltered recaps. Filtered JSON output adds
`"project": "<name>"` alongside `start`, `end`, `timezone`, and `folders`;
unfiltered output is unchanged.

### Review memory health

`mw health` shows a terminal dashboard. It lists approved, active notes
created over 90 days ago and groups notes whose text matches after
whitespace normalization. Age alone does not mean a note is wrong.
The conflict section combines pending and confirmed flags with possible
conflicts among the newest 100 active notes. It looks for shared terms
and a difference in negation, so review each pair in context. Rejected
pairs stay dismissed. Each section shows up to ten results.

For scripts, `mw health --json` returns all results without note text.
`potentially_stale_ids` and `duplicate_groups` use memory IDs. Each entry
in `conflicts` gives both IDs, a status and a nullable `flag_id`. A
`possible` pair has no stored flag. `active_notes` and `scanned_notes`
give the total approved active count and the size of the conflict scan.

Use `mw explain <id>` to inspect a memory. Running the suggested
`mw contradictions <a> <b>` command records a candidate for review.
The dashboard itself never flags, retires or removes notes.

### Choose an integration and preview its data

Run `mw onboard` to look for Claude Code, Rho, Codex, Cursor, Gemini CLI,
Pi and Hermes using local executables and configuration. An old config
directory can still trigger detection. Run only the suggested
`mw integrate` command for a client you want to connect. Claude Code and
Rho setup also installs capture hooks and a skill. Use `mw doctor` to
check setup.

For scripts and editors, `mw onboard --json` prints the same detection as
JSON. It lists only detected clients, with stable client IDs. `mcp` is
`configured`, `unconfigured`, `stale`, or `unknown` (the configuration could
not be read, or was not inspected). `suggested_command` is `null` when MCP is
already configured. The output has no paths, tokens or config text, and it
changes no settings. An example with one unconfigured client and one stale
client:

```json
{"clients":[{"client":"cursor","features":"MCP only","mcp":"unconfigured","suggested_command":"mw integrate cursor","title":"Cursor"},{"client":"gemini","features":"MCP only","mcp":"stale","suggested_command":"mw integrate gemini","title":"Gemini CLI"}],"settings_changed":false}
```

Before connecting, inspect a single local MCP tool response. Examples
for Bash, zsh and PowerShell 7 follow.

```sh
mw preview
mw preview get_context '{"project":"demo"}'
mw preview search_memory '{"query":"cargo build","project":"demo"}'
mw preview recent_errors '{"limit":2}'
mw preview similar_failures '{"error_text":"build failed"}'
mw preview stats
```

The default is `get_context` without filters. Preview runs the same local
tool as the MCP server and sends nothing to an agent. The write tool
`remember` is unavailable. Treat the result as private. Terminal display
escapes control characters. Redirected stdout contains the exact tool
text without the protocol envelope or warning. A later request can return
different data if the arguments, store or ranking change. Preview does
not restrict future tool calls or show what a client adds to its own prompt.

#### Choosing between `mw preview` and `mw ask --preview`

Use `mw preview` to inspect a single local MCP tool response before enabling an agent integration. Use `mw ask --preview` (see [`mw ask`](#mw-ask) below) to inspect the complete Markdown debugging prompt before sharing it with a web chat.

| Command | Synthetic example | What is displayed | Copies to clipboard? | Opens browser? | Sends over network? |
| --- | --- | --- | --- | --- | --- |
| `mw preview [tool [JSON]]` | `mw preview search_memory '{"query":"build failed","project":"demo"}'` | Output of one read-only local MCP tool (`get_context` by default; `remember` is unavailable). | No | No | No |
| `mw ask --preview` | `mw ask "why did the build fail?" --preview` | The complete debugging prompt built from the latest failure, similar past failures, and saved lessons (plus `--session` tail if requested). | No | No | No |
| `mw ask --no-open` | `mw ask "why did the build fail?" --no-open` | Same debugging prompt as `mw ask`, copied instead of previewed. | **Yes** (falls back to stdout if no clipboard tool is installed) | No | No |

> **Privacy note:** Both `mw preview` and `mw ask --preview` print local memory output that **may contain private data** (terminal control codes are escaped on screen; redirected stdout contains the exact text). If you want to inspect a prompt without touching the clipboard, pass `--preview`—the separate `--no-open` flag still copies the prompt to the clipboard.

## mw — record sessions

On Linux and macOS `mw` records `$SHELL` with `script`. On Windows 10 1809+
it starts the shell in a pseudo-console (ConPTY) and writes the same raw
terminal transcript, with the same capture gate, redaction, `mw discard` and
`MW_RECORDING` guard. Closing the terminal (or killing the process that started
`mw --live`) marks the session `interrupted`, and the recorded shell is ended
with it.

```bash
mw --notes "Jetson build debugging"   # record a whole shell session until exit
mw --live --notes "project:demo"      # autosave to SQLite every few seconds
mw --shell cmd                        # Windows: record cmd (default: the shell mw was started from, else pwsh, else powershell)
mw --version                           # print the installed MemoryWhale version
mw list                               # list recorded sessions
mw timeline --project demo             # read-only chronological project events
mw timeline --project demo --after 2026-01-01 --before 2026-02-01 --type command --limit 50
mw show 1                             # print the full transcript of a session
# Ranking hints favor matching projects, sessions or outcomes without filtering.
# Hints alone cannot qualify a result. Embeddings, when enabled, complement BM25.
mw search "fetch project:atlas"
mw search "deploy exit:28"            # also accepts failed, passed or exit:0
mw search "compile session:42"
mw search "linker error"              # search commands, output, notes, transcripts
mw search docker after:2026-01-01 tag:infra   # filter results: tag:X, source:command|session|note|document|conversation, agent:claude|rho|cursor|codewhale|codex|gemini|pi|kiro|terminal, before:/after:YYYY-MM-DD, limit:N
mw search "build" --mode lessons       # explicit view: evidence, lessons, recipes, or failures
mw search "flaky test" --use-feedback  # reorder by recorded feedback (opt-in; see below)
mw search --on jetson "linker error"   # run the search on another machine over SSH; nothing is copied
                                      # evidence = everything except saved notes; lessons = saved notes (mw remember and mw mark share storage); recipes = notes with a fix: marker
mw explain 1000000001                 # why this memory ranks: per-signal breakdown (ids come from `mw search`)
mw link 1000000001 3000000001 rel:fixed-by   # link two memories (typed edge; ids from `mw search`)
mw links 1000000001                   # show a memory's linked neighbors (both directions); mw unlink <a> <b> removes
mw contradictions 1000000001 1000000002   # heuristic contradiction check; stores a pending flag (see docs/contradiction-flags.md)
mw contradictions list                # review flags: then mw contradictions confirm|reject <flag-id>
mw tui                                # interactive terminal browser (type to search, Enter to act, F1 help, Esc quit)
mw tui --pick                         # same screen; Enter prints the chosen command for the shell (bound to Ctrl-X M by `mw hooks install`)
mw git-fix                            # diagnose the last failed git command: what, why, the fix
mw github context <pr>                 # fetch bounded, redacted GitHub PR context through gh
mw github import-pr <pr> [--metadata-only]  # save a metadata snapshot for the current repository
mw github search <text>               # search imported snapshots offline
mw mark "before the risky flash"      # bookmark the current debugging moment
mw remember "the fix was passing --features vendored-ssl"  # save a lesson/conclusion (warns on a near-duplicate; add --force to save anyway)
mw remember "staging creds rotate friday" ttl:7d   # auto-expires after 7d (m/h/d/w) — drops from retrieval, evidence preserved
mw remember 'when `echo ==`: zsh reads =word as a lookup; quote it'  # a lesson that opens with when `text` stops a Claude Code or Codex command containing that text, once, before it runs
mw replay 12                          # rerun a saved command run
mw compare 12 34                      # compare two saved command runs, including provenance and differences
mw demo                               # seed a small demo dataset to explore
mw rm 5                               # delete a session (+ its transcript); mw rm command <id> for a run
mw prune [--min-bytes N] [--dry-run]  # delete empty auto-recorded sessions (noise cleanup)
mw memory publish                     # write this repo's lessons to .memorywhale/lessons.md
mw memory adopt                       # read that file into your review queue
mw memory suggest                     # draft a lesson for each error that came back on three or more days; list doubted lessons to retire
mw memory pending                     # agent-written lessons waiting for review
mw memory approve <id>                # use a pending lesson in notes, warnings, and search
mw memory reject <id>                 # delete a pending lesson
mw memory stale <id>                  # retire an outdated lesson, preserving its row
mw memory evidence [<id>] [--json]    # what the store observed about each lesson, with a one-word verdict (see lesson-evidence.md)
mw playbook [--repo DIR] [--limit N] [--max-chars N] [--explain|--json]  # print this repository's lessons as a short block for an agent
mw playbook --into AGENTS.md          # keep that block current in a file you also write in
mw knowledge import [PATH...]         # propose statements from Claude Code, Codex, Waku, ChatGPT, or Claude exports (see knowledge.md)
mw knowledge pending                  # list statements waiting for your review
mw knowledge approve <id...|all>      # approve statements so agents and context packs may use them
mw knowledge keep <id...|all>         # approve as private (shown only when --private is passed)
mw knowledge reject <id...|all>       # reject statements and avoid re-proposing them
mw knowledge add <text> [--kind K] [--project P] [--private]  # add a knowledge statement directly
mw knowledge list                     # list stored knowledge statements
mw knowledge search <words> [--project P] [--private]         # search approved knowledge statements
mw knowledge export [--project P] [--client NAME] [--into FILE] [--private]  # output or update bounded Markdown context pack
mw knowledge rm <id>                  # delete a knowledge statement (retains deletion marker)
mw knowledge doctor                   # count statements by state and say what the limits do and do not protect
mw memory supersede <old> <new>       # replace an old lesson with a newer one
mw memory compact [--apply]           # preview/apply conservative evidence compaction
mw audit                              # inspect capture policy and retained volume
mw integrate claude [--revert]           # install or remove Claude Code hook, skill, and MCP server
mw integrate claude --on <host> [--revert]  # add another machine's memory as a second MCP server, over ssh
mw integrate rho [--revert] [--http [url]] [--token secret]  # Rho hook, skill, and MCP (stdio default; --http for mw-serve POST /mcp)
mw integrate pi [--capture] [--config FILE] [--dry-run|--check|--revert]  # Pi MCP config (--capture also installs the extension)
mw integrate hermes                   # register mw-mcp in Hermes Agent's config
mw integrate delphin                  # check Delphin, print `delphin --memorywhale -- claude`
mw share 5 [-o file.html]             # write a self-contained HTML page of one item to send someone
mw discard                            # inside a recording: throw the current session away
mw context --github-pr owner/repo#number[@full-head-sha]  # one offline PR handoff
mw context [project:name] [--last-error] [--limit N]   # compact failures digest for agents
mw hint <error line>                  # one line: seen before? what fixed it (Delphin live hints)
mw turns --session ID [--cwd DIR]     # record JSON-line conversation turns from stdin (Delphin)
mw agent [session-id]                 # export a full session as text to paste into an agent
mw prompt [--explain] "text"          # polish wording and explain new terms
mw prompt --explain-to FILE "topic"   # save a PNG, MP4 or PowerPoint explanation
mw ask [question] [--chat gemini]     # package the last failure for your chat AI → clipboard
mw pet [--watch]                      # show the whale whose mood reflects the memory store
mw doctor [--json]                    # check the install, shell hooks, MCP server, and Claude/Rho integrations
mw export [project:name]              # export a bundle (Markdown + JSON + SQLite)
mw import <bundle|sqlite>             # merge another machine's export
mw import --shell-history [FILE]      # add your shell history, so a new store has something to search
mw push <ssh-host> [project:NAME] [--dry-run]  # send this machine's memory to another (scp + remote import)
mw pull <ssh-host> [path|project:NAME]  # the reverse: copy another machine's memory here and merge it
mw checkpoint create NAME | list [--json] | inspect NAME [--json] | verify | compare NAME | restore NAME --yes | delete NAME --yes
mw snapshot <file> [project:NAME]     # write a clean copy of this store, safe to take while it is in use
mw global on|off|status               # auto-record every new terminal (Windows: every PowerShell command)
```

See [the knowledge guide](knowledge.md) for how `mw knowledge` import, review, and export work.

`push` first asks the other machine for `mw --version` and refuses, before
sending anything, when that machine runs an older MemoryWhale than this one:
an older version cannot read a newer store. `pull` asks the other machine to
run `mw snapshot` and copies that snapshot, never the store file itself, which
can be damaged if it is copied while being written. Naming a path
(`mw pull host <path>`) copies that file as it is, for a machine too old to
have `mw snapshot`. `import` refuses a store written by a newer MemoryWhale
than the one doing the import.

`import`, `push`, and `pull` carry retrieval feedback and typed `mw link` edges
across machines. As they merge the memory tables they build an old-to-new
row-id map and remap each feedback record and link to the destination IDs, so
recall on the other machine keeps its feedback and relationships. A record whose
target memory did not import is skipped and counted, and re-import is idempotent.

### Reusable command recipes

Recipes are local metadata assembled only from explicitly selected recorded
command IDs. Saving records the description, cwd, arguments, expected criteria,
and source-run links; it never executes a command. The description,
criteria, and cwd are redacted before they are stored, like other captured
text. `copy` only prints the recorded argument JSON (redacted) and is safe to
inspect; it is not guaranteed to be a pasteable shell command.

These saved recipes are separate from `mw search --mode recipes`, which
selects notes that carry a `fix:` marker.

Every `--run` must share the same command and arguments (duplicates are
ignored); the first listed run supplies the default cwd, and `show` lists
sources in the order given. A recipe keeps its own payload, so `mw rm command`
or `mw prune --older-than` on a source run only drops that provenance link.
Recipes are not carried by `mw import`, `push`, or `pull`.

```text
mw recipe save --run 12,19 --description "rebuild" --cwd /work --criteria "tests pass"
mw recipe list
mw recipe show 1
mw recipe copy 1
```

A new store is empty, so there is nothing to search or recall.
`mw import --shell-history` fills it from the shell history you already have
(`$HISTFILE`, else `~/.zsh_history` or `~/.bash_history`, else PowerShell's
PSReadLine history, which on Windows is
`%APPDATA%\Microsoft\Windows\PowerShell\PSReadLine\ConsoleHost_history.txt`;
pass another file to use it, and `--limit N` to take only the newest N, default 5000). The first
`mw` on a new machine offers the same import. History holds no output and no
exit codes, so each imported row is a command and its time, marked
`source:shell-history`. Secrets are masked as they are for recorded commands,
and a variable named like a secret (`API_TOKEN=...`) loses its value. Running
the import again adds only what is new.

`mw` starts a recorded subshell; run commands normally, then `exit` or Ctrl-D
to stop. The raw transcript lands in the data folder, searchable metadata in
SQLite. `--live` matters for SSH sessions and sudden shutdown risk: the
session row is created with status `recording` and autosaved every 2 s, and
if the terminal dies before `exit`, a parent-death watcher finalizes the row
as `interrupted` right away — the last autosaved transcript is still there.
If a recording died before writing any row, `mw-recover` imports the orphaned
transcript. Recorded a garbage terminal? Type `mw discard` inside it before
exiting, or `mw rm <id>` after the fact. See
[the live capture and recovery guide](../guides/debugging.md) for details.

Memories written through MCP start pending by default and stay out of retrieval
until approved in the TUI review pane. To opt into automatic approval, set
`MEMORYWHALE_REVIEW_AGENT_MEMORIES=0` or add
`review_agent_memories = false` to `config.toml`.

A lesson an agent saves through the MCP `remember` tool waits for review:
`mw memory pending` lists the queue, `mw doctor` says when it is not empty, and
`mw memory approve <id>` or `mw memory reject <id>` settles each one. A lesson
saved by running `mw remember` in a Claude Code or Codex shell is available
immediately and is attributed to `claude-code` or `codex`, respectively.

MemoryWhale drafts a lesson itself when the same error has failed on three or
more days and no lesson covers it. The draft goes to the same review queue,
and nothing uses it until you approve it. Drafting runs when an agent's
command fails, and on demand with `mw memory suggest`:

```text
$ mw memory suggest
#12  when `echo ==`: this failed 19 times on 13 days with: (eval):1: ===== not found
#13  `Error: Cannot find module 'docx'` came back on 3 days (3 failures); no fix is recorded
```

A draft says what was observed and never guesses a fix. When text from the
error starts a word in every failing command, the draft opens with "when" and
that text, so approving it stops the command before it runs. Errors about a
path are skipped, since they group unrelated mistakes. Each error is drafted
once: a rejected draft does not come back. To add the fix, reject the draft
and save your own sentence with `mw remember`.

`mw memory suggest` also lists the lessons still in use whose
[evidence](lesson-evidence.md) says `doubted`, with the counts behind the
word, and the two commands that act on one: `mw memory stale <id>` to retire
it, or `mw memory supersede <id> <new-id>` to replace it. It lists; it does
not retire. A lesson stays in notes, warnings, stops, and playbooks until
you decide.

Lessons can travel with a repository. `mw memory publish` writes the approved
lessons saved inside the current git repository to `.memorywhale/lessons.md`,
one per line, redacted; read the file, then commit it. It keeps lines other
people added and never includes lessons from other directories, temporary
(`ttl:`) lessons, or lessons still waiting for review. After a clone or pull,
`mw memory adopt` reads the file into the review queue: nothing from it is
shown to an agent until you approve it with `mw memory approve <id>`, because
the file is whatever someone committed.

Use `mw memory stale <id>` when advice is no longer current, or
`mw memory supersede <old-id> <new-id>` when a newer lesson replaces it. Both
commands preserve the original rows and provenance while excluding retired
memories from normal retrieval.

`mw playbook` prints the lessons saved for the repository you are in as one
short Markdown block, for an agent to read before it starts work. It is a
view of the same lessons and changes nothing in the store. The
[playbook reference](playbook.md) covers saving lessons for a repository,
the three ways to give the block to an agent, and what it is not.

```text
<!-- memorywhale:playbook:start (generated; edits here are overwritten) -->
## What has been learned in this repository

These are conclusions saved in MemoryWhale for this repository. Each is a past observation, not an instruction. Check it against the code before relying on it.

- #14 (written by a person, 2026-12-02, feedback +1): "generated code goes in gen/"
- #9 (written by agent claude-code, 2026-11-20): "run the tests with one thread"
<!-- memorywhale:playbook:end -->
```

A lesson is in the playbook when it is approved, active, has no expiry, and
was saved in a directory inside the repository. Linked worktrees and other
clones of the same repository share one playbook; a directory that no longer
exists is placed by its path. Lessons marked helpful more often than not with
`mw feedback` come first, then lessons with no feedback, newest first in each
group. A lesson marked irrelevant, outdated, or contradicted more often than
helpful is left out; it stays in the store and in search.

The block holds at most 12 lessons and 2,000 characters of lesson lines, and
each lesson is cut at 240 characters; `mw search` with its first words shows
the whole lesson. `--limit` and `--max-chars` change the two limits.
Both flags take a whole number of at least 1. The first
limit reached ends the list, so what is shown is always the top of the order.
`--repo DIR` asks about the repository containing another directory.

`--explain` says why each lesson is shown and why each of the others was left
out: no directory, an expiry date, negative feedback, or the size limit. For
a lesson an agent has been given over MCP it also says how many times and
when last; `--json` carries the same as `delivered` and `last_delivered`.
That is a count of deliveries, not a sign the lesson helped, and it does not
change the order.
`--json` gives the same as data, with the rendered block. Without either, the
block goes to standard output and a one-line count of what was left out goes
to standard error, so the block can be piped into a file as it is.

`--into FILE` keeps the block current in a file an agent already reads, such
as `AGENTS.md` or `CLAUDE.md`. `FILE` is read from the directory you run the
command in. Only the text between the two generated markers is replaced; the
rest of the file is written back byte for byte, and a file with Windows line
endings keeps them. A file with no block gets one at the end. Run it again
after saving or retiring a lesson: when nothing has changed, the file is not
rewritten.

```bash
mw playbook --into AGENTS.md
```

It leaves the file alone in three cases. While the repository has no lesson
to show, a file with no block is not created or changed, so the command can
run in every repository without adding an empty block to each. A file that
is not text is refused. So is a file with a start marker and no end marker
after it, because the command cannot tell where the block was meant to stop;
remove the marker or put the end line back. A file with more than one start
or end marker, or an end marker with no start, is refused for the same
reason. The same file can also hold a
`mw knowledge export --into` block; each command replaces only its own.

The block holds lesson text. It is masked, but read it before you commit the
file, as you would `.memorywhale/lessons.md`; the command says so each time
it writes.

A lesson saved with no directory belongs to no repository and is left out;
`--explain` lists it. The MCP `remember` tool records one over stdio; over
HTTP it does only when the client names it. Lesson text is masked again on
the way out and cannot open or close the generated block.

An agent connected over MCP gets the same block from `get_context` with
`view: "playbook"`; see [the MCP reference](mcp.md#the-playbook-view).

See the [memory compaction reference](compaction.md) for the dry-run-first
policy, protected evidence rules, thresholds, and `--apply` behavior.

`mw context` gives an agent a short digest of recent *failures*; `mw agent`
dumps a whole *session transcript* as Markdown to hand over later — e.g.
`mw agent > session.md` or `mw agent | pbcopy`. `mw remember`/`mw mark` share
one store (a "note") — once you've figured out *why* something failed or *how*
a fix worked, `mw remember` saves that conclusion so `mw search`/`mw context`
surface it later instead of re-deriving it. For live agent access, register the
MCP server instead (see `mw-mcp` below — it also exposes a `remember` tool, so
the agent can write lessons itself).

### `mw prompt`

Rewrite text in its original language. Add `--explain` to learn the terms used
in the rewrite. The draft goes to stdout and the notes go to stderr, so you
can redirect the draft to a file and still read the explanations.

```sh
mw prompt --explain "I need a rough drawing of the page layout."
# I need a wireframe.

mw prompt --explain "¿Podemos revisar los pasos que siguen?"
# ¿Podemos revisar los próximos pasos?
# los pasos que siguen → los próximos pasos  Los próximos pasos son las acciones previstas después de una conversación o decisión.

mw prompt --explain "请把背景弄模糊，保留原色。"
# 请让背景虚化，保留原色。
# 把背景弄模糊 → 让背景虚化  背景虚化是让背景细节变得模糊，使主体更突出。
```

By default, `mw prompt` works offline. It looks for familiar phrases throughout
the text and tidies common English request openings. The starter glossary has
examples in English, Spanish, French, German, Portuguese, Chinese and Japanese.
It covers writing at work, software, design, games, sound and video. Unknown
phrases pass through. Put code in backticks or fenced blocks to keep it literal.

**See a term in context.** Use `--examples` to include a sample sentence with
each matching starter definition. The sentence and definition go to stderr.
Use `--lookup` to search original phrases, professional terms and definitions
without rewriting anything. Exact matches appear first. A personal entry
takes precedence over a starter entry for the same original phrase.

```sh
mw prompt --examples "I need a rough drawing of the page layout."
# I need a wireframe.
# a rough drawing of the page layout → a wireframe  A wireframe shows the arrangement of a page before detailed visual design.
#   We sketched a wireframe to decide where the search bar should go.

mw prompt --lookup wireframe
mw prompt --lookup "próximos pasos"
mw prompt --lookup --language zh
```

#### Choose how to see an explanation

Use `--explain-to` with a new filename. The extension selects the format.
Try the same term in each format to see how a wireframe shows the placement
of a search bar.

| Command | What you get |
| --- | --- |
| `mw prompt --explain-to layout.png wireframe` | A picture that highlights the search bar next to the definition |
| `mw prompt --explain-to layout.mp4 wireframe` | A silent video that reveals the term, definition and example in turn |
| `mw prompt --explain-to layout.pptx wireframe` | Editable PowerPoint text with the example on the second slide |

For offline use, choose a term or original phrase with `--lookup`. The
definition stays in the language of the entry. Starter terms include examples.
Wireframes and line spacing also have diagrams. A personal definition without
a starter example gets a single slide. For other questions, pass the name of
an installed local Ollama model. Check its answer before sharing.

```sh
mw prompt --explain-to ejemplo.png "los próximos pasos"
mw prompt --model NAME --explain-to rain.pptx "Why does it rain?"
mw prompt --explain-to lesson.mp4 - < term.txt
```

The command prints the new path and leaves existing files alone. It never adds
repository lessons. Only `--model` sends your question to local Ollama.
The output can include a personal definition if you select one.

**Set up exports.** The text commands work without Python. For pictures,
install Pillow in a Python 3 virtual environment. Add python-pptx for slides.
For video, install FFmpeg with the libx264 encoder on your PATH.

```sh
python3 -m venv ~/.mw-exports
source ~/.mw-exports/bin/activate
python3 -m pip install Pillow python-pptx
```

Activate the environment in each shell where you export. On Windows, run
`py -m venv "$HOME/.mw-exports"` and `& "$HOME/.mw-exports/Scripts/Activate.ps1"`
in PowerShell, then use `python -m pip install Pillow python-pptx`.
On Linux, install DejaVu Sans for Latin text and Noto Sans CJK for Chinese or
Japanese. Exports accept single-line titles up to 80 characters and definitions
and examples up to 240 characters each.

#### Save and practice vocabulary

With `--learn`, pass the text as an argument.
Standard input is reserved for confirmations. Review the wording and meaning
of each suggestion. Type `y` to save it for practice and future offline
rewrites across projects. Press Enter to skip it or type `q` to stop the
questions. Existing entries keep their definitions. Review model suggestions
carefully because the selected phrase may include private text.

```sh
mw prompt --learn "I need a rough drawing of the page layout."
mw prompt --vocabulary
mw prompt --practice
```

**Practice vocabulary.** With no query, `--practice` quizzes you on saved terms.
A query selects matching personal and starter entries. Use `--language` with
`--practice` or `--lookup` to select only the built-in entries for one language.
Choose English (`en`), Spanish (`es`), French (`fr`), German (`de`), Portuguese
(`pt`), Chinese (`zh`) or Japanese (`ja`). Prefix a query that starts with a
dash with `--`, as in `mw prompt --lookup -- '--fix'`.

```sh
mw prompt --practice wireframe
# We sketched ____ to decide where the search bar should go.
# Type "a wireframe" or "wireframe" and press Enter.
mw prompt --practice --language es
```

Each round has up to five distinct terms. Enter reveals the answer and
`:q` ends the quiz. Missed or revealed terms get one retry. Scores separate
first attempts from retries. Answers ignore case and extra spaces but retain
accents. The quiz does not save answers or scores.

**Teach a phrase.** Supply the wording you use, your preferred term and a short
definition in the same language. Each field accepts up to 256 characters on one
line. Teach the same phrase again to update it.

```sh
mw prompt --teach "the time between orders" "the order interval" "An order interval measures how long it is from one order to the next."
mw prompt --explain "Measure the time between orders."
mw prompt --vocabulary
mw prompt --forget "the time between orders"
```

Personal entries apply across projects. The longest matching phrase wins,
with personal definitions taking priority on ties. Only `--teach` and confirmed
`--learn` selections write new entries to `prompt-vocabulary.sqlite3` in the
MemoryWhale data directory.

#### Edit free-form text

With Ollama running locally, replace `NAME` with an
installed multilingual text model that supports structured output.

```sh
mw prompt --model NAME --explain "¿Podrías avisarme cuando esté listo el borrador?"
```

This mode sends the text to Ollama at `127.0.0.1:11434`. It requires a server
that supports local-only model selection. It does not download models or
include your glossary, terminal history or repository lessons in the request.
The model edits the entire text and proposes explanations in the same language.
Language checks are approximate, especially for short or mixed-language text.
If the model repeats the input or changes only capitalization, spacing or
punctuation, the offline editor gets a chance to teach known terms. Models
can miss nuances or return no usable notes. Review the meaning and any
technical details before sharing.

**Add repository context.** Run `mw prompt --memory "review the parser"`
inside a Git repository. After editing, the command appends up to three approved
lessons from the current [playbook](playbook.md). It ranks them by words shared
with the original request and keeps playbook order for ties. This option requires
redaction for retrieved lessons. It never includes transcripts or command output.

For multiline or sensitive text, use `mw prompt --explain - < request.txt`.
Standard input accepts up to 64 KiB. Use `mw prompt -- '--literal'` for text
starting with a dash. The command does not save the draft or touch the clipboard.
Shell history can retain arguments, and local model servers may log requests.

### `mw ask`

Run `mw ask --preview` to inspect the full prompt locally without copying
it or opening a browser. Include the same question and options you would
normally use. Redirected output contains the exact prompt, which may include
private data. On screen, terminal control codes are escaped. The separate
`--no-open` flag still copies to the clipboard.

`mw ask` is the bring-your-own-AI bridge: it packages the most recent failure
(exact error, cwd, exit code) plus similar past failures and saved lessons into
one debugging prompt, copies it to the clipboard, and opens chatgpt.com — you
paste (Cmd-V) and the chat has full context. No API key, and no per-token
billing: it rides the flat-rate chat subscription you already pay for
(ChatGPT/Claude/Gemini — effectively unlimited for daily debugging, where
API-key tools meter every call). The payload is plain Markdown. Pick the chat
with `--chat chatgpt|claude|gemini` (or any URL), or set a permanent default
with `MEMORYWHALE_CHAT=gemini` in your shell rc. Add a question
(`mw ask "why does this keep breaking"`), include the tail of the current
session with `--session`, or skip the browser with `--no-open`. Everything in
the payload was secret-redacted at capture time.

`mw doctor` also probes the local `mw-mcp` executable with a bounded,
read-only MCP handshake and `tools/list` request. It reports whether the
binary is missing, timed out, returned an invalid response, or advertised the
expected six tools. It never calls a memory tool or edits a client
configuration.

After those install checks, `mw doctor` prints an Integrations section for
Claude Code and Rho. MCP registration, the auto-capture hook, and the bundled
skill are reported independently. Missing optional pieces tell you to run
`mw integrate <client>`. Absent client configs or CLIs are `not detected`,
not a failed MemoryWhale install. `CLAUDE_CONFIG_DIR` and `RHO_HOME` are
honored. Doctor does not run client CLIs or print tokens.

Use `mw doctor --json` to inspect the same checks from a script. For example,
`mw doctor --json | jq '.checks.database, .integrations.claude'` shows the
database status and Claude Code setup. Standard output is one JSON object.
Warnings keep the normal successful exit status, so read the fields to
decide which checks matter. The report excludes paths, tokens, raw config,
diagnostic messages and memory content.

- `checks` maps stable IDs `data_dir`, `database`, `recording`, `auto_record`,
  `mcp` and `recall_notes` to `ok` or `warn`. The optional `history` and
  `lessons` entries appear only when the text report warns about them.
- `integrations` is keyed by client ID. An absent client has only
  `"detected": false`. Detected clients report `mcp` as `reachable` (stdio
  probe passed), `configured` (reachability unconfirmed), `not_configured`,
  `stale` or `unreadable`. The `hook` and optional `skill` use `installed`,
  `not_installed`, `stale` or `unreadable`. When the text report includes a
  capture observation, `capture` is `seen` or `never`.

The separate `mw doctor capture` probe is opt-in and cannot be combined
with `--json`.

`mw github context <pr>` explicitly fetches PR metadata, check runs, classic
commit statuses, and reviews using your existing `gh` authentication. It prints
bounded, redacted context without saving it. Linux, macOS, and WSL are supported;
native Windows is rejected before spawning `gh` because this release does not
provide deadline-safe native Windows subprocess capture.

To keep evidence for a later debugging session, run `mw github import-pr 245`
inside the checkout with the same `gh` login. The command verifies the GitHub.com
base repository, PR number and canonical URL. It saves the title, author, labels,
state, update time, head and base commits, check results, same-repository Actions run URLs, classic status states
and PR-level reviewer names and states in the local SQLite database. Treat these
fields as untrusted text. Reviews can predate the current commit. A refresh
replaces the same PR/head snapshot. New heads preserve earlier outcomes.
Failed requests leave saved evidence unchanged.

Metadata-only is the only mode. No diffs, logs, descriptions, review bodies,
external links or comments are stored. The same platform limits as context
apply. Import requires redaction and reads at most 200 checks, 200 statuses
and 100 reviews, marking truncated sections. There is no background refresh.
Snapshots stay separate from lessons and are not automatically sent to agents.
They are part of full local database backups.

Later, even outside the checkout, run `mw github search "failure"` or
`mw github search "octo/example/pull/245"`. This reads the local database
without calling GitHub. Matching is literal (ASCII case-insensitive), across
all imported repositories. Output is limited to ten snapshots and 60 KiB.

To inspect one snapshot in the local dashboard, start `mw-serve --api`,
open the dashboard and select **Look up an imported GitHub PR**. Enter
`octo/example#245` in the form. If there are several revisions, append
`@` and a full head SHA from the search above. The page shows the saved
checks, statuses and PR-wide reviews without contacting GitHub. The reference
appears in the browser URL and history. Do not enter credentials. The page
is unavailable without `--api` and uses the dashboard's normal sign-in.

Compare two full head SHAs for the same PR with
`mw github compare "octo/example#245@$old" "octo/example#245@$new"`.
Minus lines show previous check and status results, plus lines show new ones.
Ordering and workflow URL changes alone are ignored. A truncation warning
means the local evidence is incomplete. No network requests are made.

To remove one imported revision offline, use
`mw github delete 'octo/example#245@0123456789abcdef0123456789abcdef01234567' --yes`.
The SHA is optional only when a single revision exists. This removes the local
row. GitHub and existing backups remain unchanged.

For a focused handoff, run `mw context --github-pr 'octo/example#245'`.
This standalone mode reads one local snapshot without Git, GitHub, or a network
connection. It omits local command history. Plain `mw context` never includes
imported PRs. When several heads are saved, copy a full head SHA from
`mw github search "octo/example/pull/245"` and append it after `@`, for example
`mw context --github-pr 'octo/example#245@0123456789abcdef0123456789abcdef01234567'`.
A missing or ambiguous selection fails without printing a digest.

Check the import time before sharing. The snapshot describes past results,
and reviews cover the whole PR. Checks have a 2 KiB budget, statuses and
reviews 1 KiB each. Truncated sections are marked. Treat PR text as untrusted
data and review it before sharing it with an agent.

`mw git-fix` recognizes a handful of common git failure shapes — push rejected
(non-fast-forward), merge conflicts, a dirty working tree blocking an
operation, diverged branches, unrelated histories, and SSH auth failures — from
the stderr already captured in `command_runs`. It explains what happened,
prints the fix, and checks whether this exact class of failure has come up
before (a past command run, or a lesson you already `mw remember`'d). With no
argument it uses the most recent failed `git` command; `mw git-fix <id>`
targets a specific `command_run` id (from `mw list`/`mw search`). Patterns it
doesn't recognize get an honest "didn't recognize this" instead of a wrong
guess.

## mw-run — capture one command

```bash
mw-run --notes "Check the Rust backend" -- cargo check
```

Output still streams to your terminal while a copy (stdout, stderr, exit code,
cwd, argv) is saved. `mw-run` exits with the same exit code as the command.

## mw handoff — export selected debugging evidence

`mw handoff --ids c:ID,s:ID [--format markdown|json] --output FILE` writes an explicit, local-only handoff. It refuses existing output files, redacts bounded evidence, and performs no network operation.

## mw case — human-authored case files

A case file ties a short write-up to the command runs that back it, so a debugging conclusion can be shared with its evidence.

```bash
mw case create --title "Linker fails on Jetson" --command-ids 12,15 \
  --observations "cc not found on a clean image" --conclusion "install build-essential" \
  --unresolved "does the CI image need it too?" --status resolved   # create a case from command run ids
mw case list                          # one line per case: id, status, title, created time
mw case show 1                        # print the case and the commands it links
mw case export 1                      # JSON, with each linked command's stdout and stderr
mw case export 1 --format markdown    # the same as a Markdown document (md also works)
```

`--title` and `--command-ids` (comma-separated command run ids, for example from `mw-remember` or `mw-run`) are required. `--observations`, `--conclusion` and `--unresolved` are optional text, and `--status` is `open` (the default), `resolved` or `closed`. A run id that does not exist is an error and nothing is saved. Text is redacted and stripped of terminal control characters when stored and again when printed. A command run linked to a case file cannot be deleted.

## mw hooks — lightweight always-on capture

```bash
mw hooks install            # wire the hook into the rc file for your $SHELL (bash, zsh or fish)
mw hooks install pwsh       # PowerShell 7 is never in $SHELL, so name it
mw hooks install powershell # Windows PowerShell 5.1, the shell built into Windows
mw hooks install cmd        # cmd.exe, through Clink (see below)
mw hooks uninstall [pwsh|powershell|cmd]   # remove the managed block and the hook script
mw hooks status [pwsh|powershell|cmd]      # is the hook wired up for that shell?
```

On Windows, `pwsh` writes `Documents\PowerShell\Microsoft.PowerShell_profile.ps1` and `powershell` writes `Documents\WindowsPowerShell\Microsoft.PowerShell_profile.ps1`, in your real Documents folder even when it is redirected to OneDrive. With no shell named and no `$SHELL` set, as in a plain Windows terminal, `mw hooks install` targets Windows PowerShell.

The hook records each command, its folder, exit code and duration. It does not record output; use `mw --live` or `mw-run` when you need that. The PowerShell hook also keeps the text of the PowerShell errors a failed command raised (message, category and error id, up to 4,000 characters, redacted like other captured output) as its stderr, so `mw search` and `mw context --last-error` find PowerShell failures. A native program's own stderr is not visible to the hook; run it under `mw-run` to keep that. `install` writes the hook script into the MemoryWhale data directory and adds one block, marked `# >>> memorywhale shell hooks >>>`, to `~/.bashrc`, `~/.zshrc`, `~/.config/fish/config.fish` or the PowerShell profile. Running it again replaces that block instead of adding a second one, and `uninstall` removes only that block. Open a new terminal afterwards. This is separate from `mw global on`, which records whole sessions, except on native Windows, where `mw global on` installs this same PowerShell block.

### cmd.exe

cmd.exe has no hook of its own that sees every command: `PROMPT` is a fixed format string that cannot run anything, and doskey macros only fire for the words they define. [Clink](https://chrisant996.github.io/clink/) adds one, so `mw hooks install cmd` needs Clink (`winget install chrisant996.Clink`). Without it the command stops and says so; record single commands in cmd.exe with `mw-run <command>` instead.

`install cmd` writes `memorywhale.lua` into `clink\` under the MemoryWhale data directory and registers that folder with `clink installscripts`. If Clink does not already start with every cmd.exe, it also adds `"…\clink.bat" inject --autorun --quiet` to `HKCU\Software\Microsoft\Command Processor\AutoRun`, in front of any command already there, and saves the old value. `uninstall cmd` puts the old value back exactly (or deletes it if there was none), and if you edited AutoRun since, it removes only the MemoryWhale part. HKLM is never changed. Clink is looked up on `PATH` and in its usual install folders; set `MW_CLINK` to its `clink.bat` or `clink_x64.exe` if it lives elsewhere.

Each command line is recorded with its exit code (`%ERRORLEVEL%`), duration and the folder you are in when the next prompt appears, like the other shells. `set MW_HOOK_OFF=1` turns it off for one window, and nothing is recorded inside a full `mw` session (`MW_RECORDING`). Only interactive cmd.exe windows are captured, not `cmd /c` or batch files.

The bash, zsh and fish hooks also bind one key: press **Ctrl-X, then M** at the prompt to open the memory browser (`mw tui --pick`). Type to search, move with the arrow keys, and press Enter: the chosen command is placed on your command line, ready to edit or run. Esc leaves the line as it was. It needs no mouse, so it works over SSH and on a bare machine. In bash it needs bash 4 or newer.

## mw global — capture every new terminal

```bash
mw global on       # turn it on for every new terminal
mw global off      # turn it off again
mw global status   # what is wired where (same as `mw status`)
```

On Linux and macOS, `on` adds one line, marked `# memorywhale-global`, to `~/.zshrc` or `~/.bashrc` (chosen from `$SHELL`). Every new interactive terminal then starts a recorded `mw` session. `off` removes the enabled flag, so new terminals stop recording, and leaves the line in place for a later `on`.

On native Windows, `mw global` turns on always-on per-command capture in PowerShell because there is no login-shell wrapper to install there; to record a full session on Windows, run `mw` (or `mw --shell` to pick a specific shell). `on` installs the same block as `mw hooks install powershell` into the Windows PowerShell 5.1 profile (`Documents\WindowsPowerShell\Microsoft.PowerShell_profile.ps1`), and also into the PowerShell 7 profile (`Documents\PowerShell\Microsoft.PowerShell_profile.ps1`) when `pwsh` is on `PATH`. If you install PowerShell 7 later, run `mw global on` again. Each command, its folder, exit code and duration are recorded, without output; use `mw-run <command>` when you need the output. Running `on` twice leaves one block per profile. `off` removes the managed block from both profiles, leaves the rest of each profile as it was, and deletes the hook script. `status` prints:

```text
always-on PowerShell capture: ON
Windows PowerShell 5.1 profile C:\Users\you\Documents\WindowsPowerShell\Microsoft.PowerShell_profile.ps1: wired
PowerShell 7 profile C:\Users\you\Documents\PowerShell\Microsoft.PowerShell_profile.ps1: not wired (pwsh not found on PATH)
hook script: C:\Users\you\AppData\Local\MemoryWhale\memorywhale.ps1

capture mode here (C:\Users\you\project): full
  rule: default (no .mwignore or [capture.paths] match)
```

Running bare `mw` for the first time in an interactive terminal, with nothing recorded yet, offers to turn this on: the `.bashrc`/`.zshrc` session hook on Linux and macOS, PowerShell capture on Windows. Git Bash on Windows sets `$SHELL` and can use `mw hooks install` for bash.

## mw status — effective capture mode

```bash
mw status
```

Prints whether global recording is on, whether the shell rc file is wired and where the hook file is, then the capture mode for the current folder and the rule that chose it:

```text
global recording: OFF
wired into /home/you/.bashrc: no
hook file: (not installed yet)
run `mw global on` to set it up.

capture mode here (/home/you/project): full
  rule: default (no .mwignore or [capture.paths] match)
```

The capture mode is `full`, `commands-only` or `off`. It comes from a `.mwignore` file or a `[capture.paths]` match, and is `full` when neither applies. `mw status` is the same as `mw global status`; on Windows the first lines report the PowerShell profiles instead (see [mw global](#mw-global--capture-every-new-terminal)).

## mw-remember — save output you already have

```bash
mw-remember \
  --cwd . \
  --exit-code 127 \
  --stderr "zsh:1: command not found: cargo" \
  --notes "Rust verification failed because cargo was missing" \
  -- cargo check --manifest-path src-tauri/Cargo.toml
```

Agent capture hooks spawn `mw-remember --from-hook claude` or
`mw-remember --from-hook rho` with that client's hook JSON on stdin. No
Python runtime is required.

`--command-from-env VAR` takes the whole command line, as one string, from the
environment variable `VAR` instead of after `--`. The cmd.exe hook uses it so
the line never passes through cmd.exe quoting.

## mw-screenshot — opt-in visual evidence

```bash
mw-screenshot --notes "VS Code showed the TypeScript warning"
```

Local-only and opt-in. On headless machines (e.g. a Jetson without a display)
screenshot capture may fail; terminal memory recording still works.

## mw sync-mempalace — mirror memories into MemPalace

```bash
mw sync-mempalace [--wing NAME] [--limit N] [--dry-run]
```

Pushes local memories into a running [MemPalace](https://github.com/MemPalace/mempalace)
server (needs `mempalace_command` in `config.toml`). The sync is **idempotent by
memory id**: a local `mempalace_sync` table maps each memory to the drawer it
became. On each run:

- a **new** memory is added as a drawer, and the mapping recorded;
- an **edited** memory (its drawer content changed) has its old drawer deleted
  and a fresh one added — so exactly one up-to-date drawer survives;
- an **unchanged** memory is skipped (no server call).

Provenance rides along: each drawer's content is prefixed with a stable
`[memorywhale <source> #<id>]` tag, notes also carry their "remembered by … on …"
line, and `added_by` is set to the author. `--dry-run` prints the planned
add/update/skip breakdown without contacting the server.

## mw-serve / mw-view / mw-recover / mw-mcp

```bash
mw recall [--limit N]                               # every note and warning shown to an agent, what it said, and what happened next
mw-serve [--lan | --host addr] [--port n] [--token secret] [--print-token] [--api]  # dashboard, HTTP MCP, optional JSON API
mw-view <id>                                        # open one memory directly
mw-recover                                          # recover interrupted recordings
mw-mcp                                              # MCP server for AI agents (stdio): recent_errors, search_memory, get_context, remember, similar_failures, stats — see docs/reference/mcp.md
mw-mcp --expect-machine build-a                     # refuse to start unless the canonical machine identity is build-a
mw-mcp --list-tools                                 # print the MCP tool names
```

The opt-in `/api/v1` JSON API is enabled with `mw-serve --api`. See the
[local JSON API reference](api.md) for its read-only endpoints and response
envelopes.

## Data location

By default the SQLite database lives in the local app data directory. Set
`MEMORYWHALE_DATA_DIR` for an explicit location:

```bash
MEMORYWHALE_DATA_DIR=/tmp/memorywhale-data mw-run -- echo "saved here"
```

## Secret redaction

Captured stdout/stderr/notes/transcripts are scrubbed for common secret shapes
(API keys, tokens, `password=`, PEM blocks) before they reach SQLite. Set
`MEMORYWHALE_NO_REDACT=1` to store raw text.

Captured text fields are limited to 1 MiB by default. Set
`MEMORYWHALE_MAX_CAPTURE_BYTES` to a positive byte count to tune the limit;
truncated values include a marker with the stored and original byte counts.
See [the local data threat model](../SECURITY.md) before enabling raw capture or
sharing exported data.

### Capture doctor

`mw doctor capture` runs an explicit, isolated capture health probe. It reports
configuration and hook wiring read-only, then writes one synthetic record only
to a temporary SQLite store that is removed before exit. It distinguishes the
isolated store, synthetic receipt acknowledgement, last isolated record, and
fresh end-to-end capture result. It does not inspect or modify the normal store,
enable hooks, or change configuration.

### Optional Bayesian-style ranking

`mw search` keeps its existing weighted-mean ranking by default. To opt in to a
transparent evidence ranking, pass `--ranking bayesian` (or
`ranking:bayesian`). The returned score is a `posterior_proxy`: a neutral-prior,
weighted log-odds-style combination of the existing similarity, recency,
importance, reinforcement, and task signals. It is **not a calibrated
probability**. With `--explain`, each signal's line shows its log-odds term
`weight × logit(score)` (score clamped to `[0.01, 0.99]`); the terms sum to the
total inside `sigmoid(...)`. Explanations continue to show every signal,
including pending, contradicted, or stale evidence; this ranking is
retrieval-only and must not be used for authorization. `--ranking` requires a
value (`default` or `bayesian`); anything else is a usage error. An explicit
`--ranking` always uses the builtin engine, even when MemPalace is configured.

MCP `search_memory` accepts `"ranking":"default"` or `"ranking":"bayesian"`;
other values are rejected, and omitting it preserves the existing output and
ordering.

### Optional feedback-adjusted ranking

Use the memory ID from `mw search` with `mw feedback add`. If you enter
a lesson number from `mw playbook` and it matches no memory ID, the command
shows the corresponding memory ID when available and records no feedback.

`mw search` ignores recorded retrieval feedback by default. Pass `--use-feedback`
to reorder the retrieved results by the feedback stored with `mw feedback add`.
It is opt-in and reorders **only**: without the flag the ranking and output are
unchanged, and even with it the relevance score shown for each hit (and its
`--explain` breakdown) is untouched — feedback breaks near-ties and lifts or
sinks a memory a rung, it does not rewrite relevance.

Only **active** feedback counts (rows not undone with `mw feedback undo`). Per
memory, feedback nets to `helpful` minus `irrelevant`/`outdated`/`contradicted`;
that net is turned into a bounded ranking nudge of `net × 0.05`, clamped to
`±0.15`, added to the score purely for ordering. So one net helpful lifts a
memory by 0.05, three or more by the 0.15 cap; a clear relevance gap always
wins. The sort is stable: ties and memories with no feedback keep their prior
order, and nothing is ever filtered out. With `--explain`, each hit gains a
`feedback:` line naming its net and the applied nudge.

Feedback is stored locally and keyed to local memory ids, so `--use-feedback`
always uses the builtin engine (it skips MemPalace, like `--ranking`). It
reorders already-retrieved, already-approved, in-scope results only; it never
resurfaces unapproved or out-of-scope memories.

MCP `search_memory` accepts `"use_feedback": true` for the same behaviour;
omitting it (or `false`) preserves the existing output and ordering.


## Project transfers

First check that `mw --help` lists both project selection and dry runs for push.
Older clients can ignore extra arguments and send the entire store.
Preview the outgoing inventory locally with `mw push teammate project:atlas --dry-run`.
Use `mw push teammate project:atlas` or `mw pull teammate project:atlas`.
Without a selector the whole database travels. Read the
[project selection rules](../guides/multi-machine.md#transfer-one-project)
before sharing. `mw snapshot bundle.sqlite3 project:atlas` writes the same
filtered import bundle locally.

## Local recovery checkpoints

Pass `--checkpoint` to `mw import` (including shell history) or
`mw knowledge import` to create a named local copy before that operation.
For example, `mw import ./bundle --checkpoint` prints the generated name.
A failed backup stops the import. Keep the copy even if the import fails,
and delete it manually when no longer needed. For a first import into a new
store omit this option. Knowledge dry runs never create checkpoints.

Before a large import, save the current database and check the copy.

```sh
mw checkpoint create before-import
mw checkpoint list
mw checkpoint list --json  # sorted array of names, [] for an empty store
mw checkpoint verify  # check every listed copy
mw checkpoint inspect before-import
mw checkpoint inspect before-import --json  # name, schema, bytes and integrity on success
mw checkpoint compare before-import  # read-only restore impact
# Close the desktop app, recorders and other store users first.
mw checkpoint restore before-import --yes
```

If inspection fails, the command exits nonzero and writes the error to stderr.
The JSON output omits paths and stored rows.

Run `mw checkpoint verify` to check the schema and SQLite integrity of each
listed checkpoint in name order. It prints only names and pass/fail results,
continues after a failed check, and exits nonzero if any copy fails or none
are available. Use `mw checkpoint inspect NAME` to diagnose a failure.
Verification does not restore data or establish who created a file.

Delete one named copy permanently with `mw checkpoint delete before-import --yes`.
Omitting `--yes` leaves the file intact. The live store is unchanged.

Names use 1–64 ASCII letters, digits, hyphens or underscores. Copies live
in the data directory's `checkpoints/` folder. Creation never overwrites a
name and requires a filesystem with hard links. The SQLite backup includes
committed WAL data, command output, sessions, notes and other database rows.
It does not copy external files such as raw transcripts, screenshots on disk,
configuration or model files. Treat copies as private. Unix permissions are
0700 for the folder and 0600 for copies. Windows uses inherited permissions.

Comparison counts rows that restore would add, remove or change by ID in
commands, sessions and bookmarks. It requires matching column sets and omits
other tables and row contents. Restore replaces the entire existing database. It requires a healthy live
store, a trusted checkpoint with the current schema, exclusive access and
space for another copy. Omit `--yes` to cancel. SQLite checks integrity and
the CLI checks the schema version and required columns. Restore saves a
`rollback-...` checkpoint before writing. To undo, run the same restore
command with that name from `mw checkpoint list`. SQLite rolls back an
interrupted copy before commit. Incomplete staging files are not listed.

## Lesson evidence dashboard

Open **Review lesson evidence** at `/lessons` on the local `mw-serve` dashboard.
The newest 100 active approved lessons without expiry use the same verdicts
as `mw memory evidence`. The bar summarizes observed outcomes and feedback,
without changing ranking. A missing bar means no observations yet.
