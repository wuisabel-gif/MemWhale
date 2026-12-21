# Knowledge memory

MemoryWhale's debugging memory records what a terminal did. Knowledge memory
is a second, opt-in store for durable statements you want several assistants
to share: a preference, a fact about you, a project decision, a standing
instruction. The design proposal is
[ADR 0001](https://github.com/wuisabel-gif/MemWhale/pull/522), still under review.

Nothing is used until you approve it, and a store that never runs a
`mw knowledge` command behaves as it did before.

## Bring in what you have already said

```bash
mw knowledge import
```

With no arguments, this reads every source it finds on this machine:

| Source | Where it looks | What it takes |
| --- | --- | --- |
| Claude Code memory files | `~/.claude/projects/<project>/memory/*.md` | Each file's one-line `description`. |
| Claude Code transcripts | `~/.claude/projects/<project>/*.jsonl` | Sentences you typed that state a preference, a fact about you, a decision, a project fact, or a standing instruction. |
| Codex sessions | `~/.codex/sessions/**/rollout-*.jsonl` and `~/.codex/archived_sessions/rollout-*.jsonl`, including `.jsonl.zst` | The same, from what you typed. |
| Waku Agent home | `$WAKU_HOME/state.db`, or `~/.waku/state.db` | The same, from what you wrote to Waku, plus each fact Waku saved, as `subject: content`. |
| ChatGPT export | A `.zip` in `~/Downloads` that holds `conversations.json`, or its unpacked folder | The same, from your messages. |
| Claude chat export | The same, for a Claude export | The same, from your messages. |

ChatGPT and Claude do not let another program read your conversations, so
those two need one manual step first. In ChatGPT: Settings, Data controls,
Export data. In Claude: Settings, Privacy, Export data. Each emails a download
link; save the file to `~/Downloads` and run the import again.

To import one file or folder, name it:

```bash
mw knowledge import ~/Downloads/my-export.zip
```

Preview the review queue before saving anything:

```bash
mw knowledge import --dry-run
mw knowledge import --dry-run ~/Downloads/my-export.zip
```

The first command discovers sources as usual. The second checks just the
named export. Both report how many statements would enter review, how many
are already known, how many look like secrets and how many files could not
be read. No conversation text is printed. The preview checks duplicates
within the batch and against pending, approved and rejected statements.
It runs in memory, leaves the review queue unchanged and creates no database
on a fresh profile. Remove `--dry-run` to import for review.

MemoryWhale reads ZIP files directly, one `conversations*.json` entry at a
time. Each entry may contain up to 1 GiB of uncompressed data. Oversized,
encrypted or damaged conversation entries count as unreadable. Other entries
can still import. For a larger conversation file, unpack it and import the
JSON file directly.

Only what you typed is read. Assistant replies, tool output, and text a client
adds to your turn are skipped, and so are questions, code blocks, and long
pasted text. A sentence that still looks like it holds a secret after masking
is not stored. Running the import again proposes nothing it has seen before,
including statements you rejected.

Extraction uses fixed sentence patterns in English, Simplified and
Traditional Chinese, Japanese, Korean, Spanish, French, German, Brazilian Portuguese, Arabic, and Persian. It recognizes `。`, `！`, `？`, and `؟` sentence endings.
Chinese, Japanese, and Korean statements use a 10-character minimum because
they convey more per character; the minimum for other languages is 20. A
Japanese or Korean sentence that ends as a question (`か`, `かな`, `까요`,
`습니까`) or a Persian sentence that opens with `آیا` is skipped even without a question mark. The extractor favors a short review queue
over finding everything, and it will miss statements phrased another way. The
curated Claude Code memory files are the richest source.

## Between machines

`mw push`, `mw pull`, and `mw import` carry decided statements: approved
ones arrive approved, rejected and archived ones arrive as they were.
Statements waiting for review and statements kept private are not copied,
and a statement the receiving store already holds keeps the decision made
there. The other machine's audit trail is not copied; each arrival is
recorded once as `imported`. See the
[multi-machine guide](../guides/multi-machine.md).

## Review

```bash
mw knowledge pending
```

```bash
mw knowledge approve 3 7
```

| Command | Effect |
| --- | --- |
| `mw knowledge approve <id...\|all>` | Use the statement. Agents and context packs may show it. |
| `mw knowledge keep <id...\|all>` | Use the statement, but keep it private: shown only when you ask with `--private`. |
| `mw knowledge reject <id...\|all>` | Do not use it, and do not propose it again. |
| `mw knowledge rm <id>` | Delete it. A record that something was deleted stays; its text does not. |

There is no setting that approves statements automatically.

## Use

```bash
mw knowledge add "I prefer small pull requests" --kind preference
```

```bash
mw knowledge search pull requests --project alpha
```

```bash
mw knowledge export --project alpha --client claude-code
```

`export` prints a bounded Markdown block between
`<!-- memorywhale:knowledge:start -->` and `<!-- memorywhale:knowledge:end -->`
markers. Paste it into a chat, or into a `CLAUDE.md` or `AGENTS.md` file.
Each statement is quoted as a fact with its source and date, and the block
says it is not an instruction.

To keep an assistant's instruction file current, name the file:

```bash
mw knowledge export --into ~/.codex/AGENTS.md
```

Only the block between the markers is written. The first time it is added at
the end; after that it is replaced in place, and every line you wrote
yourself stays as it is. MemoryWhale edits an instruction file only when you
name it in this command.

A statement about a project or a decision belongs to the folder it was said
in, and is shown only with `--project <that folder>`. Other statements are
global.

## Limits, stated plainly

- Project and private limits decide what a configured client is shown. They
  are not a security boundary: any program running as you can read the store
  file.
- MemoryWhale does not read or write the memory built into ChatGPT or Claude.
  Neither offers a way to.
- The ChatGPT and Claude export parsers follow the publicly described
  structure of `conversations.json`. They have not yet been checked against a
  real export.
- Waku keeps its home in `.waku` under the folder it was started from unless
  `WAKU_HOME` is set, so a home elsewhere is not found. Pass it:
  `mw knowledge import /path/to/.waku`. The store is opened read-only. Checked
  against a home written by Waku 0.1.19.
- When Waku records the source of a chat message, import reads only user
  messages marked `cli`. Older stores without the `source` column still import
  user messages, so check their proposals for messages from gateways.
- Knowledge never reaches debugging recall. The command stop, failure notes,
  the MCP tools, `mw export`, and `mw memory publish` do not read it.
