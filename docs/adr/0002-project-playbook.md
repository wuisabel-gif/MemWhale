# ADR 0002: A project playbook, handed to an agent when a task starts

- Status: **proposed**. Items 1 and 2 of section 10 are merged; items 3 to 8
  are open as pull requests, listed there.
- Date proposed: 2026-12-15
- Baseline: main at `2ae02b9`, product 0.40.0, `memorywhale-core` 0.14.1,
  SQLite schema 17.

## Context

MemoryWhale reaches an agent on three occasions today:

1. **A command failed.** The capture hook answers with a recall note that
   names a past fix or a saved lesson (`recall_hints`, kind `note`).
2. **A command is about to run.** A lesson that names the command's text
   stops it once (`lesson_before`, kind `stopped`), or a warning is shown.
3. **The agent asks.** It calls one of the six MCP tools.

All three wait for something to go wrong, or for the agent to think of
asking. Nothing hands an agent what this repository has already learned
before it starts work. `docs/guides/agent-memory.md` lists that as the first
step of its roadmap ("Retrieve relevant memory when a task starts"), and #283
asks for it in one client.

The request behind this record is wider than that one step: use the memory
MemoryWhale already holds to make an agent better at the work, not only
quicker at recovering from a failure it has seen. This ADR takes the smallest
piece of that request. Two larger pieces are named under "Not in this
record".

### What the project's own numbers say

`benchmarks/agent_eval/AGENT_EVAL.md` reports project-specific fixes solved
25% cold and 96% with memory. In that eval the harness puts the right memory
into the prompt. It measures what an agent does once the memory is in hand,
and says so. In the product, the memory gets into the prompt only after the
failure, through occasions 1 to 3. A playbook is the missing delivery for the
case where no failure has happened yet.

### What the research says (retrieved 2026-12-15)

These were read as search summaries of the papers, not the full papers. Treat
each as "published claim, to be re-read before it is relied on".

| Paper | Claim | What carries over |
| --- | --- | --- |
| [Dynamic Cheatsheet](https://arxiv.org/abs/2504.07952) (Suzgun et al., EACL 2026) | A model given a small, curated memory of strategies that persists across queries improves with no change to its weights. The authors report Claude 3.5 Sonnet's accuracy more than doubling on AIME exams. The memory is kept short on purpose. | A short curated block in every task beats a large retrieved one. |
| [ExpeL](https://arxiv.org/abs/2308.10144) (Zhao et al., AAAI 2024) | An agent gathers experience on training tasks, then derives natural-language insights and reuses them. | Insights should be scored by how they did, and weak ones dropped. |
| [Reflexion](https://arxiv.org/abs/2303.11366) (Shinn et al., NeurIPS 2023) | An agent writes a reflection after a failed attempt and reads it on the next one. | MemoryWhale's `remember` and recall notes already do this. |

Two limits on carrying these over:

1. In all three, a model writes and rewrites the memory with no reviewer.
   MemoryWhale calls no model and, while review is on (the default), keeps
   a person's approval between an agent's conclusion and its reuse. This
   record keeps both rules.
2. Their gains were measured on streams of similar benchmark problems. Work
   in one repository is less uniform. The size of the effect here is unknown
   until it is measured (section 8).

### What exists already (audit)

| Area | Where | What it does |
| --- | --- | --- |
| Lessons | `bookmarks` table; `remember_as` in `crates/mw-cli/src/lib.rs` | Masked on write with `sanitize_capture`. Agent-written lessons wait with `approved = 0` while review is on. Lifecycle is `status` (`active`, `stale`, superseded, expired) and `expires_at`. |
| Repository scope | `publish_repo_lessons` in `lib.rs` | A lesson belongs to the repository its `cwd` resolves to. `mw memory publish` selects approved, active, permanent lessons with a `cwd` inside the repository. |
| A gap in that scope | `remember_tool` in `crates/mw-cli/src/mcp/tools.rs` | The MCP `remember` tool calls `remember_as(text, None, "agent", ..)`. A lesson an agent saves over MCP has no `cwd`, so it belongs to no repository. |
| Context for an agent | `get_context` in `mcp/tools.rs` | The top 8 memories of every kind for a project tag, engine-ranked. Evidence and lessons are mixed, there is no size limit, and no outcome is considered. |
| Outcomes | `recall_hints` table, `recall_stats` in `lib.rs` | Counts notes shown, followed, and worked, and stops and warnings followed by a pass, read back from the runs. The counts cover the whole store. A row holds the hint's text, not the id of the lesson it showed. |
| Feedback | `retrieval_feedback` table, `feedback_rerank` in `lib.rs` | `helpful`, `irrelevant`, `outdated`, `contradicted` per memory. Opt-in, reorders only, capped at 0.15. |
| Lesson quality | #853 | Open. Read-only evidence-based scores for saved lessons. |
| Generated block in a file | `context_pack` and `pack_into` in `crates/mw-cli/src/knowledge.rs` | Writes a bounded Markdown block between generated markers, replaced in place, only in a file the person names. The marker text is fixed to knowledge. |
| Agent hooks | `crates/mw-cli/src/integrate/claude/mod.rs` | The Claude Code integration installs `PreToolUse`, `PostToolUse`, and `PostToolUseFailure`. It installs nothing that runs when a session or a prompt starts. |

## Decision

### 1. The playbook is a view of lessons, not a third memory

A playbook is the short list of approved lessons for one repository, ordered
by evidence and cut to a fixed size. It stores nothing of its own. Every line
is an approved row in `bookmarks`, shown with its id.

Approved does not always mean reviewed. With `review_agent_memories = false`
an agent's lesson is approved on entry, and `approve_note` leaves no record
of which approvals a person made. The block therefore never says a person
approved a line. It marks each lesson an agent wrote as agent-written.

It reads `bookmarks` only. Knowledge statements stay in their own pack, so
ADR 0001's rule holds: knowledge never changes debugging behavior, and
lessons can travel with a repository while knowledge cannot.

MemoryWhale still calls no model. Nothing in this record summarizes, merges,
or rewrites a lesson.

### 2. What a lesson is gets wider, and says so

Today a lesson is "what fixed this". A playbook is only useful if a lesson
can also be "how this is done here": the release steps, the test that must
run before a push, the directory generated code goes in. Those are saved the
same way, with `mw remember` or the `remember` tool, and reviewed the same
way.

This is a change of wording, not of storage. The README's "debugging memory"
line and `docs/concepts/memory.md` are updated in the release that ships the
first usable command, not before. `CONTRIBUTING.md` keeps "autonomous
coding-agent behavior" and "model provider routing" out of scope, and a
playbook is neither: it is retrieval with a different trigger.

### 3. Which lessons are in it

A lesson is included when all of these hold:

- `approved = 1` and `status = 'active'`;
- `expires_at` is null, the same rule `mw memory publish` uses for temporary
  lessons;
- its `cwd` is in the repository asked about. A directory that still exists
  is asked which repository it is in (`repository::discover`), so linked
  worktrees and clones of one repository share a playbook. A directory that
  is gone is placed by its path under the worktree root. This is wider than
  `publish_repo_lessons`, which matches by worktree root alone: an agent
  working in a linked worktree saves its lessons there, and the main
  checkout has to see them.

A lesson with no `cwd` is left out and counted, and the output says how many
were left out and why. The gap in the audit table is closed separately (#860):
over stdio the `remember` tool records the directory its server was started
in when the client gives none. Over HTTP the server's directory is not the
client's, so nothing is recorded unless the client passes `cwd`. Capture
rules then apply to that directory, as they do for `mw remember`.

There are no global lessons in a playbook. A lesson that applies everywhere
is a knowledge statement or a line in the person's own instruction file.

### 4. Order and size

The playbook does not invent a score. It uses the one #853 defines. Until
#853 lands the order is:

1. lessons with net positive active feedback, newest first;
2. lessons with no feedback, newest first.

A lesson with net negative active feedback is left out and counted. It is
not deleted and still appears in search. `mw memory stale` remains the way to
retire it.

The default size is 12 lessons and 2,000 characters, whichever is reached
first, each lesson cut at 240 characters with its id so the rest can be
read. Characters are counted over the lesson lines, not the fixed heading
around them. The first limit reached ends the list: a shorter lesson further
down is not moved up to fill the space, so the order shown is always the
rank order. Both limits can be set on the command. The limit matters more than the
order: the block is paid for in every task, and the papers above kept theirs
short.

`--explain` prints, for each lesson, why it is in and where it ranks, and
lists what was left out with the reason. A person can always see why an agent
was shown a line.

### 5. What the block looks like

The two lessons below are made up to show the format.

```text
<!-- memorywhale:playbook:start (generated; edits here are overwritten) -->
## What has been learned in this repository

These are conclusions saved in MemoryWhale for this repository. Each is a past observation, not an instruction. Check it against the code before relying on it.

- #398 (written by agent Claude Code, 2026-10-15, feedback +2): "when `mw global on` ..."
- #412 (written by a person, 2026-11-24): "cargo test needs --test-threads=1 on Windows; the tests share ~/.memorywhale"
<!-- memorywhale:playbook:end -->
```

Each line carries the id, who wrote it, the date it was saved, and any
feedback. An agent-written lesson says so. Nothing is shown as verified
unless a recorded run supports it, which follows Article IV of the
constitution.

The line shows a date, not an age. The same store then gives the same block
tomorrow, which the assembly test in section 8 needs, and an instruction
file kept current with `--into` does not change every day.

Lesson text and an agent's name are masked again on the way out, put on one
line, and cannot open or close a generated block.

### 6. How it reaches an agent

Three ways, from least to most automatic. Each is a separate pull request and
each works without the next.

1. **Print it.** `mw playbook` prints the block for the current repository.
   `--repo <dir>`, `--limit`, `--max-chars`, `--explain`, and `--json`. The
   first draft of this record said `--project`. A lesson carries the
   directory it was saved in, not a project tag, and matching by project
   name would merge unrelated repositories that share a folder name, so the
   command takes a directory instead.
2. **Keep an instruction file current.** `mw playbook --into AGENTS.md`
   writes the block between its markers, as `mw knowledge export --into`
   does. The code that replaces a block takes the marker pair as an argument
   so both features share it. MemoryWhale edits a file only when the person
   names it. The file is left alone when there is no lesson to show and it
   has no block, when it is not text, and when its markers are not one
   matching pair. When nothing has changed it is not rewritten.
3. **Serve it over MCP.** `get_context` gains an optional `view` argument;
   `view: "playbook"` returns the block for the repository the stdio server
   was started in, or the one named with `cwd`, which HTTP needs. With no
   `view`, `get_context` answers exactly as it does today. This keeps the
   tool count at six, so no client has to be configured again and no
   integration guide changes its tool list.

Putting the playbook into an agent's context without the agent asking needs a
hook that runs when a session or a prompt starts. That is per client and not
in this record. When it is built it follows the acceptance criteria #283
already sets: off by default, the person's request kept whole, a small
documented budget, retrieved text treated as data, and no stall when the
store is missing. Each client's hook contract is confirmed against a pinned
version first.

### 7. Recording what was shown

To let #853 score a lesson by what happened after it was shown, a hint has to
say which lesson it showed. Migration 18 adds a nullable `lesson_id` to
`recall_hints`, filled when `matching_lesson` or `lesson_before` shows a
lesson. Old rows keep null.

A playbook delivered over MCP is recorded in a table of its own,
`playbook_deliveries`, one row per lesson. The first draft of this record
put these rows in `recall_hints` with kind `playbook`. That table requires a
command run for every row, and a delivery has none; and `mw recall`, the
dashboard, and the desktop tray show every hint that is not a draft, so a
binary from before the migration would have shown each delivery as a
warning. A separate table has neither problem, and an older binary ignores
it.

A delivery is recorded as a delivery and nothing more. A task that goes well
after a playbook was shown is not counted as the playbook working: there is
no run to compare it with. Whether the playbook helps is answered by the
evaluation in section 8, not by this table.

This step can be deferred. Steps 1 to 3 of section 6 work without it.

### 8. How it is judged

No claim about the playbook goes into the README before these exist:

- **A deterministic test of assembly.** A seeded store with approved,
  pending, stale, expired, other-repository, no-`cwd`, and negative-feedback
  lessons produces the same block byte for byte.
- **A new arm in the agent eval.** The harness stops injecting the right
  memory. It seeds a store, runs the real `mw playbook`, and gives the agent
  that block and the task. Two task sets: the existing project-specific
  fixes, and a new set of tasks where nothing has failed yet and the lesson
  is a convention.
- **Two models.** The same arm with a large model and a small one. The
  question is whether the block closes some of the distance between them.
- **A harm arm.** The same tasks with a playbook holding lessons that are
  out of date. A playbook that helps by 20 points when right and costs 30
  when stale is not worth shipping without section 7.
- **Terminal-Bench**, when the planned run carries memory across tasks.

Results are reported the way `AGENT_EVAL.md` reports them now: synthetic
tasks, a model as judge, run-to-run variance, and no field claim.

The first run is in #864. A lesson that fit in the block was applied every
time, by both models. At the default size 8 to 11 of 12 lessons fit, and a
task whose lesson was left out did no better than with no playbook. An
out-of-date lesson was followed in 53% to 100% of answers and cost more on
tasks a model could solve alone than a right one gained. The agents could not
read a repository, so the last figure is a worst case. On these numbers the
harm arm's condition holds: the playbook should not be called finished
without section 7.

### 9. Where the code goes

| Piece | Crate | Reason |
| --- | --- | --- |
| Selection, order, size, rendering | `mw-cli` (new `playbook.rs`) | Lessons and their writes live here. `lib.rs` is over 6,000 lines, so this does not go in it. |
| Marker replacement | `mw-cli` (new `generated_block.rs`); `knowledge::pack_into` calls it | Shared, not copied. |
| Command | `mw-cli` (`mw playbook`) | New command; no existing command changes. |
| MCP | `mw-cli/src/mcp/tools.rs` | Two optional arguments on `get_context`: `view` and `cwd`. |
| Migration 18 | `mw-cli` `lib.rs` `migrate` | Where every migration is. |
| Eval arm | `benchmarks/agent_eval` | Beside the eval it extends. |

`memorywhale-core` is not changed.

### 10. Cut into pull requests

1. `playbook.rs`: selection, order, size, and rendering as functions over a
   connection, with the assembly test from section 8. Merged as #856.
2. `mw playbook` with `--repo`, `--limit`, `--max-chars`, `--explain`,
   `--json`, and shell completions. Merged as #858.
3. `--into <file>`, with the marker replacement taking its markers as an
   argument and the knowledge tests unchanged. Open as #859.
4. `get_context` with `view: "playbook"`, and `docs/reference/mcp.md`. Open
   as #861, on top of #859 and #860.
5. The `remember` tool records a directory (section 3). Open as #860, on
   `main`.
6. Migration 18 and `lesson_id` on hints (section 7), with migration and
   older-binary tests. Open as #863, on top of #861. Decision 8 recommends
   merging it only after the eval.
7. The eval arm and its report (section 8). Open as #864, on `main`.
8. Docs: a reference page, the CLI reference, the README and
   `docs/concepts/memory.md` wording (section 2). Open as #865, on top of
   #861, without the README: that wording waits for a decision on what #864
   supports.

## Not in this record

Each of these needs its own ADR.

- **Proposed consolidation.** An agent reads several lessons and proposes one
  that replaces them; the person approves it and the old ones are superseded
  with their rows kept. This is how a playbook stays short as lessons pile
  up. It can be built on `remember`, the review queue, and
  `mw memory supersede` without MemoryWhale calling a model.
- **Procedures.** Command sequences that end in success again and again in
  one repository, offered as steps with a link to each run. Today a
  successful run is the first thing compaction shrinks and cannot be looked
  up by task.
- **A task-start hook for any client** (section 6).
- **Model routing.** Outside the project's scope by `CONTRIBUTING.md`.

## Decisions put to the maintainer

1. **Scope.** May a lesson be "how this is done here" as well as "what fixed
   this", with the README and concepts page reworded to match? Everything
   else depends on this.
2. **Name.** `mw playbook`, or a subcommand such as `mw memory playbook`?
   Recommended: `mw playbook`, since it is read far more often than
   `mw memory` is.
3. **MCP surface.** An optional `view` on `get_context`, or a seventh tool?
   Recommended: the argument. A seventh tool is easier for a model to find
   but changes every integration guide and the "six tools" wording.
4. **Size.** 12 lessons and 2,000 characters by default?
5. **Agent-written lessons.** Do approved agent lessons rank with human ones,
   or below them? Recommended: with them, labeled. Approval is the gate.
6. **Order before #853.** Ship with feedback and recency, or wait for #853?
   Recommended: ship. The order changes later without changing the command.
7. **Negative feedback.** Leave such a lesson out and count it, or show it
   marked? Recommended: leave it out. The block is for an agent, and an
   agent reads a marked line as a line.
8. **Migration 18.** With the first release, or after the eval shows the
   playbook is worth keeping? Recommended: after.
9. **Global lessons.** Keep them out (section 3), or allow a flag?
10. **Naming the repository.** `--repo <dir>` and repository identity across
    worktrees (sections 3 and 6), as built, or the `--project` tag the first
    draft proposed?

## Consequences

- A lesson carries more weight than before. Today a stale lesson is shown
  when its failure comes back. In a playbook it is shown on every task until
  someone retires it. Section 7 and #853 are the defense, and the age on
  each line is the stopgap.
- Every task pays for the block. The size limit is a cost decision as much
  as a quality one.
- A block written into `AGENTS.md` or `CLAUDE.md` in a public repository
  publishes those lessons once the file is committed. `mw memory publish`
  already has this property and says "read the file, then commit it"; the
  `--into` output has to say the same.
- "MemoryWhale makes your agent better" is a stronger claim than
  "MemoryWhale remembers what happened". The README does not make it until
  section 8 has numbers, and then only with the caveats the eval states.
- Two generated blocks can now sit in one instruction file, one for
  knowledge and one for the playbook. Their headings have to make the
  difference plain: what the person said about themselves, and what was
  learned in this repository.
