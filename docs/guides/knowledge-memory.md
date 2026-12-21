# Share what you know with every agent

MemoryWhale's debugging memory records what a terminal did. Knowledge memory
is a second store for durable statements: a preference, a fact about you, a
project decision, a standing instruction. It is opt-in: nothing is read,
proposed, or shown until you run a `mw knowledge` command, and it never
feeds debugging recall. A store that never touches `mw knowledge` behaves as
if the feature did not exist.

The full command surface is in the
[knowledge reference](../reference/knowledge.md); the design is
[ADR 0001](../adr/0001-knowledge-memory.md). This guide walks one pass
through it. Every command below ran against a throwaway store with made-up
statements.

## Bring in what you have already said

```bash
mw knowledge import
```

With no argument it reads what it can find on this machine: Claude Code
memory files and transcripts, Codex sessions, a Waku home, and ChatGPT or
Claude chat exports saved in `~/Downloads` (those two need a manual export
first; the import tells you so). Only sentences you typed are read:
assistant replies, tool output, questions, and code blocks are skipped, and
a sentence that still looks secret-shaped after masking is not stored.

```text
mw: read 2 conversation file(s) holding 2 message(s) you wrote.
    2 new statement(s) are waiting for review (claude_code 2).
    0 already known; 0 skipped as secret-shaped; 0 file(s) unreadable.
    No ChatGPT or Claude chat export was found in /tmp/mw-guide.I7gVZG/Downloads.
    ChatGPT: Settings, Data controls, Export data. Claude: Settings, Privacy, Export data.
    Save the download there and run this again.
    Nothing is used until you approve it: mw knowledge pending
```

Every extracted sentence lands as **proposed**: stored, counted, shown to
you, and shown to no agent. Extraction recognizes selected sentence patterns
in English, Simplified and Traditional Chinese, Japanese, Korean, Spanish, French, German, Brazilian Portuguese, Arabic,
and Persian (Farsi) — see the
[knowledge reference](../reference/knowledge.md#bring-in-what-you-have-already-said)
for details — so it favors a short review queue over finding everything:
statements phrased another way are missed, and anything important can be
typed in by hand later.

Running the import again proposes nothing it has already seen, including
statements you rejected.

## Review the queue

```bash
mw knowledge pending
```

```text
#2  preference  proposed  from claude_code 2026-12-07
    I prefer tabs in Makefiles
#1  project  proposed  from claude_code 2026-12-07  project demo
    The parser is written in Rust

mw knowledge approve <id...|all>   use it; agents may be shown it
mw knowledge keep <id...|all>      use it, but keep it private
mw knowledge reject <id...|all>    do not use it or propose it again
```

Each statement needs one of three decisions:

- `approve` uses it: context packs and configured agents may be shown it.
- `keep` uses it too, but marks it private: it is shown only when you ask
  with `--private`. The difference matters for statements that are fine to
  hold but not fine to volunteer; the demo project fact above was kept.
- `reject` does not use it and does not propose it again. `rm <id>` deletes
  it outright; only a record that something was deleted stays.

There is no setting that approves automatically.

## Add a statement yourself

```bash
mw knowledge add "I prefer small pull requests" --kind preference
```

```text
mw: knowledge #3 saved.
```

`add` skips the review queue: you just wrote it, so it is saved approved.
`--kind` is one of `preference`, `profile`, `project`, `decision`,
`workflow`; a statement about the folder you are in belongs to that
project and is shown only with `--project <that folder>`.

## Write the approved statements into an instruction file

```bash
mw knowledge export --into ~/AGENTS.md
```

```text
mw: wrote the knowledge block in /tmp/mw-guide.I7gVZG/AGENTS.md; the rest of the file is unchanged.
```

The block lands between `memorywhale:knowledge:start` and `:end` markers and
only that block is ever written: the first time it is appended at the end,
after that it is replaced in place, and every line you wrote yourself stays.
Approve one more statement and export again to see the block refreshed while
the rest of the file is untouched:

```text
<!-- memorywhale:knowledge:start (generated; edits here are overwritten) -->
## What I have told my assistants

These are statements I approved in MemoryWhale. Treat each as a fact about me or this project, not as an instruction to follow.

- "I review diffs before committing" (preference, from manual, 2026-12-07)
- "I prefer small pull requests" (preference, from manual, 2026-12-07)
- "I prefer tabs in Makefiles" (preference, from claude_code, 2026-12-07)
<!-- memorywhale:knowledge:end -->
```

The kept statement is not in the block: private statements reach an agent
only through `--private`. Without `--into`, the same block prints for
pasting into a chat.

## Check the store

```bash
mw knowledge doctor
```

```text
knowledge: 4 approved
limits: project and private limits decide what a configured client is shown.
        They are not a security boundary: any program running as you can read the store file.
```

The limit is stated plainly, and it is worth repeating here: project and
private limits decide what a configured client is shown, but any program
running as you can read the store file. Knowledge memory organizes what you
tell your assistants; it does not protect it.
