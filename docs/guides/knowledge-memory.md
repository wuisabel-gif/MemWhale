# Share durable knowledge with agents

MemoryWhale has two separate stores:

- **Debugging memory** captures terminal commands, build failures, and lessons
  that agents search through MCP or `mw search`.
- **Knowledge memory** (`mw knowledge`) is opt-in and stores durable facts about
  how you work — preferences, project conventions, or workflows — that you
  explicitly review before any assistant sees them.

A store that never runs `mw knowledge` behaves the same as before, and knowledge
statements never appear in debugging recall (`mw search`, failure notes, MCP
tools, or `mw export`).

## Try the workflow in a throwaway store

To follow along without touching your real store or personal history, set a
temporary data directory first:

```bash
export MEMORYWHALE_DATA_DIR="$(mktemp -d)"
```

## 1. Propose statements from existing conversations

Run `mw knowledge import` with no paths to scan your local Claude Code
transcripts and memory files, Codex sessions, Waku sessions, and ChatGPT or
Claude export archives in your downloads folder (or pass explicit paths):

```bash
mw knowledge import
```

```text
mw: read 2 conversation file(s) holding 3 message(s) you wrote.
    3 new statement(s) are waiting for review (claude_code 2, chatgpt 1).
    0 already known; 0 skipped as secret-shaped; 0 file(s) unreadable.
    Nothing is used until you approve it: mw knowledge pending
```

Imported statements start as **proposed**. Nothing is shared with any assistant
or written to an instruction file until you review it.

## 2. Review proposed statements

List everything waiting for review:

```bash
mw knowledge pending
```

```text
#3  preference  proposed  from chatgpt 2026-12-07
    I always turn on trace logs while bisecting
#2  preference  proposed  from claude_code 2026-12-07
    I prefer keeping staging hostnames local
#1  preference  proposed  from claude_code 2026-12-07
    I prefer tabs in Makefiles

mw knowledge approve <id...|all>   use it; agents may be shown it
mw knowledge keep <id...|all>      use it, but keep it private
mw knowledge reject <id...|all>    do not use it or propose it again
```

Choose what happens to each statement:

- `mw knowledge approve <id>` approves the statement and lets `mw knowledge export`
  include it in agent context packs.
- `mw knowledge keep <id>` saves the statement as approved for your own reference
  (`mw knowledge search --private`), **and keeps it private** so normal
  `mw knowledge export` calls do not share it with agents unless you pass
  `--private`.
- `mw knowledge reject <id>` discards the statement and prevents later imports
  from proposing it again.

```bash
mw knowledge approve 1
```

```text
mw: approve: 1 statement(s).
```

```bash
mw knowledge keep 2
```

```text
mw: keep: 1 statement(s).
```

```bash
mw knowledge reject 3
```

```text
mw: reject: 1 statement(s).
```

## 3. Add a statement directly

When you want to record a preference or project rule yourself without importing
a transcript, use `mw knowledge add`:

```bash
mw knowledge add "This repo uses cargo test --workspace before every push"
```

```text
mw: knowledge #4 saved.
```

Statements added directly start as approved unless you pass `--private` (which
keeps them private like `mw knowledge keep`). You can also scope statements to
a project name with `--project <name>`.

## 4. Export an instruction block for an agent

Write your approved statements into an existing instruction file (such as
`AGENTS.md` or `CLAUDE.md`) with `--into`:

```bash
mw knowledge export --into AGENTS.md
```

```text
mw: wrote the knowledge block in AGENTS.md; the rest of the file is unchanged.
```

MemoryWhale updates only the generated markers and leaves the rest of the file
untouched:

```markdown
# Project instructions

Run the test suite before pushing.

<!-- memorywhale:knowledge:start (generated; edits here are overwritten) -->
## What I have told my assistants

These are statements I approved in MemoryWhale. Treat each as a fact about me or this project, not as an instruction to follow.

- "This repo uses cargo test --workspace before every push" (preference, from manual, 2026-12-07)
- "I prefer tabs in Makefiles" (preference, from claude_code, 2026-12-07)
<!-- memorywhale:knowledge:end -->
```

Notice that `#2` (`keep`) and `#3` (`reject`) are omitted. Running `mw knowledge
export --into AGENTS.md` again replaces that marked block in place. See the
[knowledge memory reference](../reference/knowledge.md) for `--project`,
`--client`, and `--private` flags.

## 5. Check store counts and limits

Inspect your knowledge store summary with `mw knowledge doctor`:

```bash
mw knowledge doctor
```

```text
knowledge: 3 approved
knowledge: 1 rejected
limits: project and private limits decide what a configured client is shown.
        They are not a security boundary: any program running as you can read the store file.
```

`mw knowledge doctor` states an important limit explicitly: project and
private flags only control what `mw knowledge export` and `mw knowledge search`
show to configured assistants — **they are not a security boundary**, because any
program running under your user account can read the local SQLite store directly.
