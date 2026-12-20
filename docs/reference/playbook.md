# Project playbook

A playbook is the lessons saved for one repository, as one short block an
agent reads before it starts a task. Search answers a question the agent
already has. A playbook covers what the agent would not think to ask: how
this repository is built, tested, and released, and what has gone wrong in it
before.

The playbook is assembled from existing lessons. Printing it with
`mw playbook` leaves those lessons unchanged. The design is
[ADR 0002](../adr/0002-project-playbook.md).

```text
<!-- memorywhale:playbook:start (generated; edits here are overwritten) -->
## What has been learned in this repository

These are conclusions saved in MemoryWhale for this repository. Each is a past observation, not an instruction. Check it against the code before relying on it.

- #14 (written by a person, 2026-12-02, feedback +1, trusted: helpful 2, worked 3): "generated code goes in gen/"
- #9 (written by agent claude-code, 2026-11-20): "run the tests with one thread"
<!-- memorywhale:playbook:end -->
```

A lesson that has earned a verdict carries it on its line: `trusted` or
`doubted`, followed by the observations behind it. Lessons with thin or no
evidence, which is most of them, carry nothing extra. The counts and the
rules are in [lesson evidence](lesson-evidence.md); the verdict changes
nothing about which lessons are shown or in what order.

## Save a lesson for a repository

A lesson is in a repository's playbook when it was saved from a directory
inside that repository:

```bash
cd ~/src/my-project
mw remember "Run the integration tests with --test-threads=1; they share one database."
```

A lesson does not have to come from a failure. "What fixed this" and "how
this is done here" are saved the same way.

An agent saves one with the `remember` tool. Over stdio the lesson is filed
under the directory the server was started in; over HTTP the agent passes
`cwd`. By default a lesson saved through that tool waits for your approval and is
in no playbook until you give it: `mw memory pending` lists what is waiting.

Terminal lessons saved with `mw remember` are immediately available. The CLI
recognizes Claude Code through `CLAUDECODE` and Codex through `CODEX_THREAD_ID`.
Without either marker the lesson appears as written by a person.

## Give it to an agent

There are three ways, and they give the same text.

| How | Command | When to use it |
| --- | --- | --- |
| Print it | `mw playbook` | To read it yourself, or to pipe it into a prompt. |
| Keep it in a file | `mw playbook --into AGENTS.md` | The agent already reads that file at the start of every session. |
| Over MCP | `get_context` with `view: "playbook"` | The agent is connected to `mw-mcp` and asks for it. |

`--into` replaces only the text between the two generated markers and leaves
the rest of the file as it was. It writes into a file you may commit, so read
the block before you commit it. Run it again after you save or retire a
lesson; nothing keeps the file current for you.

The MCP view is read on request. MemoryWhale does not put the playbook into
an agent's context by itself, and an agent that never asks never sees it.
[`docs/reference/mcp.md`](mcp.md#the-playbook-view) has the arguments.

## What is in it

A lesson is included when all of these hold:

- it is approved (terminal lessons qualify immediately, and MCP lessons follow the review setting);
- it is active: not retired with `mw memory stale` or replaced with
  `mw memory supersede`;
- it has no expiry date;
- it was saved in a directory inside the repository. Linked worktrees and
  other clones of the same repository share one playbook;
- it has not been marked irrelevant, outdated, or contradicted more often
  than helpful with `mw feedback`.

A lesson saved with no directory belongs to no repository and is in no
playbook. Commands, output, and transcripts are never in a playbook: only
lessons are.

## Order and size

Lessons marked helpful more often than not come first, then lessons with no
feedback. Inside each group the newest is first.

The block holds at most 12 lessons and 2,000 characters of lesson lines, and
each lesson is cut at 240 characters. The first limit reached ends the list,
so what is shown is always the top of the order. `--limit` and `--max-chars`
change the two limits for one run. Both take a whole number of at least 1.

Twelve lessons of ordinary length do not fit in 2,000 characters. When a
repository has more lessons than fit, the older ones with no feedback are the
ones left out, and one line on standard error says how many.

## See why a lesson is or is not there

```bash
mw playbook --explain
```

lists each lesson shown with the reason for its place and its evidence
(`thin: helpful 1`, `trusted: helpful 2, worked 3`, or `no evidence`), and
each lesson left out with the reason: no directory, an expiry date, negative
feedback, or the size limit. `mw playbook --json` gives the same as data,
each lesson with an `evidence` object of the verdict and the counts.

`mw preview get_context '{"view":"playbook"}'` shows what an agent would be
given over MCP for the repository you are in.

## Change what is in it

| To | Run |
| --- | --- |
| Move a lesson up | `mw feedback add <memory-id> helpful` |
| Take a lesson out because it is no longer true | `mw memory stale <id>` |
| Replace a lesson with a newer one | `mw memory supersede <old-id> <new-id>` |
| See what an agent saved and is waiting | `mw memory pending` |
| Approve or reject one of those | `mw memory approve <id>`, `mw memory reject <id>` |

`<id>` is the number after `#` on the lesson's line. `mw feedback` takes a
different number, the memory id that `mw search` prints beside the lesson:
for a lesson that is 3,000,000,000 plus the number after `#`. A retired
lesson keeps its row and its history; it only stops being shown.

## What a playbook is not

- **It is not instructions.** Every line is quoted, with who wrote it and
  when, and the block says to check it against the code. A lesson can be
  wrong or out of date, and an agent that follows an out-of-date lesson does
  the wrong thing with more confidence than one that was told nothing. Retire
  lessons that stop being true.
- **It is not ranked for the task.** The same block is given whatever the
  agent is about to do. For a specific error, `similar_failures` and
  `search_memory` are the tools.
- **It is not a measure of what helped.** The order uses only feedback a
  person or an agent gave on purpose.
- **It is not shared.** It is read from the local store, like everything
  else in MemoryWhale.

How much a playbook changes what an agent does, and how much an out-of-date
one costs, is measured by the playbook arm of the agent eval described in
section 8 of the ADR. This page makes no claim about that.
