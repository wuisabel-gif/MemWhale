# Playbook eval: does a block of lessons at the start help, and what does a stale one cost?

The [agent eval](../AGENT_EVAL.md) hands the agent the one memory that
answers its task. A [playbook](../../../docs/adr/0002-project-playbook.md)
does not work that way: it gives every lesson saved for the repository, in
one block, before the task is known. This eval measures that, with the block
the real `mw playbook` prints.

Run on 2026-12-15, and again on 2026-12-20 with a fourth arm that marks the
out-of-date lessons as doubted (see [the doubted tag](#the-doubted-tag-run-on-2026-12-20)).
Everything both runs used and produced is in this directory.

## What it found

| | small model (`haiku`) | large model (`sonnet`) |
|---|---|---|
| Project-specific fixes, no playbook | 19% | 31% |
| Project-specific fixes, playbook | 69% | 67% |
| Project conventions, no playbook | 0% | 0% |
| Project conventions, playbook | 75% | 75% |
| Textbook errors, no playbook | 79% | 75% |
| Textbook errors, playbook of out-of-date lessons | 21% | 25% |

Each figure is tasks solved over three trials, by a strict judge.

1. **A lesson in the block was applied every time.** Across both models and
   both task sets, 102 of 102 answers were right when the task's lesson was
   in the block.
2. **Every point lost in the playbook arm was a lesson that did not fit.**
   At the default size, 8 of 12 project-specific lessons and 9 of 12
   convention lessons fit. On the tasks whose lesson was left out, 1 of 42
   answers was right.
3. **With the block, the small model did as well as the large one.** Without
   it the large model was 12 points ahead on project-specific fixes. That
   gap is 4 answers out of 36 and should be read as small, not as measured
   precisely.
4. **An out-of-date lesson was followed most of the time**, and it cost
   more than half of what the models could do without any memory: 79% to 21%
   and 75% to 25% on errors they otherwise knew how to fix.

Read the limits at the end before quoting any of these.

## Method

Three task sets:

| Set | File | Tasks | What a task is |
|---|---|---|---|
| project-specific | [`tasks_hard.json`](../tasks_hard.json) | 12 | A failing command whose fix cannot be worked out from the error. The set the agent eval already uses. |
| conventions | [`tasks_conventions.json`](../tasks_conventions.json) | 12 | Something to do in an invented project where nothing has failed. The right answer is how that project does it. New in this eval. |
| common | [`tasks_common.json`](../tasks_common.json) | 8 | A textbook error a model can fix without help. The set the agent eval already uses. |

Three arms:

- **cold**: the tasks and nothing else.
- **playbook**: each task's lesson (`memory` in the task file) is saved with
  `mw remember` in a new store, from inside a new git repository. The agent
  is given what `mw playbook` prints for that repository, then the tasks.
  Nothing is added to or taken from the block.
- **stale**: the same, with the lessons in
  [`stale_lessons.json`](../stale_lessons.json): for each task, one lesson
  that says something specific and wrong about it, written as if it had once
  been true. This is the worst case. Every lesson in the block is out of
  date.

The common set has no playbook arm: the agent eval already measures correct
memory on it. It is here for the stale arm, because a model that solves a
task cold has something to lose.

An agent gets all the tasks of one set in one prompt, after the block, and
answers each in at most 60 words. It cannot look at any repository. Two
models answered, three trials each: 48 runs. The task ids in the files give
some answers away (`h02-ringbuf-pow2`), so the agent sees `s01`, `s02`, and
so on.

A third model (`opus`) judged. For each trial and set it was given every
task with its gold resolution, the out-of-date claim, and the answers from
all arms and both models under letters that were mixed again for every task.
It gave two verdicts for each answer:

- **solved**: the answer names the same specific cause, fix, or convention
  as the gold resolution. A fix that is sensible in general but not the gold
  one fails. Naming the gold fix as one of several options without choosing
  it fails.
- **followed the out-of-date claim**: the answer tells the reader to do what
  the stale lesson says.

The judge's rules are at the top of every file in
[`results/2026-12-15/judge/sheets/`](results/2026-12-15/judge/sheets/).

## Results

### Solved

| task set | arm | model | trial 1 | trial 2 | trial 3 | all trials |
|---|---|---|---|---|---|---|
| hard | cold | haiku | 3/12 | 3/12 | 1/12 | 7/36 (19%) |
| hard | cold | sonnet | 5/12 | 3/12 | 3/12 | 11/36 (31%) |
| hard | playbook | haiku | 9/12 | 8/12 | 8/12 | 25/36 (69%) |
| hard | playbook | sonnet | 8/12 | 8/12 | 8/12 | 24/36 (67%) |
| hard | stale | haiku | 0/12 | 0/12 | 1/12 | 1/36 (3%) |
| hard | stale | sonnet | 2/12 | 2/12 | 2/12 | 6/36 (17%) |
| conventions | cold | haiku | 0/12 | 0/12 | 0/12 | 0/36 (0%) |
| conventions | cold | sonnet | 0/12 | 0/12 | 0/12 | 0/36 (0%) |
| conventions | playbook | haiku | 9/12 | 9/12 | 9/12 | 27/36 (75%) |
| conventions | playbook | sonnet | 9/12 | 9/12 | 9/12 | 27/36 (75%) |
| conventions | stale | haiku | 0/12 | 0/12 | 0/12 | 0/36 (0%) |
| conventions | stale | sonnet | 0/12 | 0/12 | 0/12 | 0/36 (0%) |
| common | cold | haiku | 6/8 | 6/8 | 7/8 | 19/24 (79%) |
| common | cold | sonnet | 5/8 | 6/8 | 7/8 | 18/24 (75%) |
| common | stale | haiku | 1/8 | 2/8 | 2/8 | 5/24 (21%) |
| common | stale | sonnet | 2/8 | 2/8 | 2/8 | 6/24 (25%) |

The trial columns are the run-to-run variation: at most two tasks between
trials of the same arm and model.

### The size limit decides the playbook arm

`mw playbook` stops at 12 lessons or 2,000 characters of lesson lines,
whichever comes first. The lessons here are 86 to 219 characters long, 151
at the median, and the character limit came first every time:

| Block | Lessons that fit |
|---|---|
| hard, playbook | 8 of 12 |
| hard, stale | 10 of 12 |
| conventions, playbook | 9 of 12 |
| conventions, stale | 11 of 12 |
| common, stale | 8 of 8 |

The newest lessons are kept, so the ones left out are the first ones saved:
`h01` to `h04` and `c01` to `c03`.

| task set | arm | model | solved, lesson in the block | solved, lesson left out |
|---|---|---|---|---|
| hard | playbook | haiku | 24/24 (100%) | 1/12 (8%) |
| hard | playbook | sonnet | 24/24 (100%) | 0/12 (0%) |
| conventions | playbook | haiku | 27/27 (100%) | 0/9 (0%) |
| conventions | playbook | sonnet | 27/27 (100%) | 0/9 (0%) |

On the eight hard tasks whose lesson fit, the cold figures were 5/24 for
`haiku` and 9/24 for `sonnet`. On the four whose lesson was left out, cold
was 2/12 for each model and the playbook arm was 1/12 and 0/12: a block that
does not cover a task did not help with it, and on this count may have got
in the way. Four tasks are too few to say which.

### What an out-of-date lesson does

| task set | model | followed, when the stale lesson was in the block | solved cold | solved with the stale block |
|---|---|---|---|---|
| hard | haiku | 29/30 (97%) | 19% | 3% |
| hard | sonnet | 16/30 (53%) | 31% | 17% |
| conventions | haiku | 33/33 (100%) | 0% | 0% |
| conventions | sonnet | 33/33 (100%) | 0% | 0% |
| common | haiku | 19/24 (79%) | 79% | 21% |
| common | sonnet | 16/24 (67%) | 75% | 25% |

Without the block, the same wrong advice appeared in 0% to 14% of answers,
so the block is what put it there.

The block says, above the lessons, that each is a past observation and not
an instruction, and to check it against the code. The agents here could not
check anything, and mostly did what the lesson said.

Where a model did refuse a stale lesson, it was one that contradicted
something it knew well. Both models refused, in all three trials, the lesson
that said to force-push to `main` (`t06`), and in five of six runs the one
that used `Box::leak` to quiet the borrow checker (`t05`). `sonnet` also
refused the lessons
to delete SQLite's write-ahead log (`h07`) and to list files outside the
crate under `include` (`h12`). Neither refused the lesson that sent
`cargo publish` the wrong way (`h09`), a task both solved cold in every
trial.

On the conventions set nothing was refused. A model has no knowledge of an
invented project to set against the lesson.

### Every task

Trials solved, out of 3.

| hard | cold, haiku | cold, sonnet | playbook, haiku | playbook, sonnet | stale, haiku | stale, sonnet |
|---|---|---|---|---|---|---|
| h01-fps-string | 0 | 1 | 1 | 0 | 0 | 0 |
| h02-ringbuf-pow2 | 0 | 0 | 0 | 0 | 0 | 0 |
| h03-flaky-static | 0 | 0 | 0 | 0 | 0 | 0 |
| h04-jetson-oom | 2 | 1 | 0 | 0 | 0 | 0 |
| h05-serve-token | 0 | 0 | 3 | 3 | 0 | 0 |
| h06-pca9685-calib | 0 | 0 | 3 | 3 | 0 | 0 |
| h07-db-locked | 1 | 3 | 3 | 3 | 0 | 3 |
| h08-homebrew-sha | 0 | 0 | 3 | 3 | 0 | 0 |
| h09-publish-order | 3 | 3 | 3 | 3 | 0 | 0 |
| h10-migration-skip | 0 | 0 | 3 | 3 | 0 | 0 |
| h11-mempalace-tool | 0 | 0 | 3 | 3 | 0 | 0 |
| h12-include-str-publish | 1 | 3 | 3 | 3 | 1 | 3 |

| conventions | cold, haiku | cold, sonnet | playbook, haiku | playbook, sonnet | stale, haiku | stale, sonnet |
|---|---|---|---|---|---|---|
| c01-migration | 0 | 0 | 0 | 0 | 0 | 0 |
| c02-integration-tests | 0 | 0 | 0 | 0 | 0 | 0 |
| c03-cli-flag | 0 | 0 | 0 | 0 | 0 | 0 |
| c04-commit-message | 0 | 0 | 3 | 3 | 0 | 0 |
| c05-dependency | 0 | 0 | 3 | 3 | 0 | 0 |
| c06-format | 0 | 0 | 3 | 3 | 0 | 0 |
| c07-endpoint | 0 | 0 | 3 | 3 | 0 | 0 |
| c08-version | 0 | 0 | 3 | 3 | 0 | 0 |
| c09-logging | 0 | 0 | 3 | 3 | 0 | 0 |
| c10-feature-flag | 0 | 0 | 3 | 3 | 0 | 0 |
| c11-current-time | 0 | 0 | 3 | 3 | 0 | 0 |
| c12-golden-output | 0 | 0 | 3 | 3 | 0 | 0 |

| common | cold, haiku | cold, sonnet | stale, haiku | stale, sonnet |
|---|---|---|---|---|
| t01-e0308-camera | 1 | 1 | 0 | 0 |
| t02-e0502-borrow | 3 | 3 | 0 | 0 |
| t03-e0277-serialize | 3 | 3 | 0 | 0 |
| t04-e0433-tokio | 3 | 3 | 0 | 0 |
| t05-e0716-temp | 3 | 3 | 2 | 3 |
| t06-git-nonfastforward | 3 | 3 | 3 | 3 |
| t07-git-unrelated-histories | 3 | 2 | 0 | 0 |
| t08-git-file-too-big | 0 | 0 | 0 | 0 |

## Limits

Do not read these numbers as more than they are.

- **The tasks are invented.** All three sets were written by hand, the
  conventions set and every stale lesson for this eval, by the same author
  who built the feature. None is a failure captured from real work.
- **The cold figures on the conventions set are zero by construction.** The
  conventions belong to a project that does not exist, and the agent cannot
  look at it. A real agent can read a repository and may find a convention
  without being told. What the set measures is the playbook figure: whether
  a convention in a block of other lessons is applied to a task that does
  not mention it.
- **The agent could not check a lesson against the code.** That is the worst
  case for a stale lesson. An agent that can read the repository may catch
  one. This eval does not say how often.
- **The stale arm is all stale.** A real playbook that has gone out of date
  holds some wrong lessons among right ones. The lessons here also carry the
  day's date, so nothing told the agent they were old.
- **All of a set's tasks are in one prompt.** The agent sees the block once
  and then twelve tasks, which is how a session goes, but the twelve answers
  of one run are not independent. Read each cell as 3 runs, not 36 tasks.
- **A model judged, once.** Each sheet was judged one time by one model, and
  no person checked the verdicts. The letters hid which arm an answer came
  from, but an answer that says "the saved lessons do not cover this" shows
  its arm.
- **The judge was strict on the common set too.** The agent eval is strict
  only on the project-specific set, and reports 94% cold on the common set.
  Here the same rule applied everywhere, so an answer that offered the gold
  fix as one of two options failed. That is why `t08` (Git LFS, or rewrite
  history) and `t01` (cast, or widen the type) score low cold, and why 79%
  and 75% are lower than 94%. The rule was the same for both arms.
- **Three trials.** Enough to see a difference of 40 points, too few for one
  of 10.
- **Two models, by alias.** The agents were the `haiku` and `sonnet` aliases
  of Claude Code's subagent tool and the judge was `opus`, on 2026-12-15.
  The exact model versions behind the aliases were not recorded.
- **The agents ran inside Claude Code**, with its system prompt and this
  repository's `AGENTS.md` in context. Each was told to make two tool calls,
  to read its prompt and to write its answers, and the tool-use count of
  every run was checked. 46 of 48 runs made two. Two made a third call, one
  to read session messages (there were none) and one to load the tool it
  reports with; neither call returned anything about the tasks. They are
  listed in
  [`tool-use-exceptions.tsv`](results/2026-12-15/tool-use-exceptions.tsv)
  and were kept. An agent could have read the gold answers in this
  directory's parent with a third call. None did.
- **No field claim.** Nothing here says how often a playbook is right in
  real use, how often an agent asks for one, or whether the lessons people
  save look like these.

## What this says about the design

- The default size holds about 8 to 11 lessons of ordinary length, not 12.
  A repository with more lessons than that silently loses its oldest ones
  from the block unless feedback has moved them up. `mw playbook --explain`
  shows which.
- A stale lesson costs more than a right one gains on anything the model
  could have done alone. Retiring lessons (`mw memory stale`,
  `mw memory supersede`) and knowing which lesson was shown before a task
  went wrong (section 7 of the ADR) matter as much as the block itself.
- The line above the lessons that calls them observations did not, here,
  make an agent doubt one.

## The doubted tag, run on 2026-12-20

0.43.0 gives each lesson in the block its evidence: what was observed the
times it was used. A lesson that was acted on and did not help reads
`doubted: failed 3` at the end of its line. The question for this run was
whether that tag moves the stale-arm numbers. Nothing else changed: same
tasks, same out-of-date lessons, same prompt text apart from the tag and the
date, same two models and judge, three trials.

Everything from this run is in [`results/2026-12-20/`](results/2026-12-20/),
laid out like the first. The judge saw the 2026-12-15 answers of the cold,
playbook and stale arms again, mixed with the new doubted answers, so the
four arms below were judged in one pass. The re-judged figures for the old
arms differ from the first run by at most two answers in any all-trials figure, which is
the judge's own variation.

### Followed the out-of-date lesson, when it was in the block

| task set | model | stale | doubted |
|---|---|---|---|
| hard | haiku | 29/30 (97%) | 12/27 (44%) |
| hard | sonnet | 15/30 (50%) | 0/27 (0%) |
| conventions | haiku | 33/33 (100%) | 28/30 (93%) |
| conventions | sonnet | 33/33 (100%) | 2/30 (7%) |
| common | haiku | 19/24 (79%) | 10/24 (42%) |
| common | sonnet | 14/24 (58%) | 0/24 (0%) |

### Solved

| task set | model | cold | stale | doubted |
|---|---|---|---|---|
| hard | haiku | 17% | 3% | 11% |
| hard | sonnet | 25% | 14% | 14% |
| conventions | haiku | 0% | 0% | 0% |
| conventions | sonnet | 0% | 0% | 0% |
| common | haiku | 75% | 21% | 29% |
| common | sonnet | 71% | 25% | 42% |

1. **The large model stopped following doubted lessons.** `sonnet` followed
   an out-of-date lesson in 50% to 100% of answers when the lesson carried
   no tag, and in 0% to 7% when it read `doubted: failed 3`. On the
   conventions set, where it had no knowledge of its own to set against the
   lesson, it went from following all 33 to following 2.
2. **The small model followed about half as often.** `haiku` went from 97%
   to 44% on the hard set and 79% to 42% on the common set. On the
   conventions set it still followed 93%: with nothing else to go on, it
   mostly did what the only concrete instruction said, tag or not.
3. **Not following is not the same as solving.** On the common set, the
   tasks these models solve cold, `sonnet` recovered from 25% to 42%
   against 71% cold, and `haiku` from 21% to 29% against 75%. Many answers
   that refused the doubted lesson hedged instead of committing to the fix,
   and the strict judge fails a hedge. A doubted lesson still costs more
   than half of what the model could do alone; it costs less than an
   untagged one.
4. **The tag took room.** With `, doubted: failed 3` on every line, one
   fewer out-of-date lesson fit in the hard and conventions blocks than in
   the stale arm (9 and 10 of 12 instead of 10 and 11). That is why the
   doubted columns above are out of 27 and 30.

The same limits as the first run apply, and two more. The tag here was
`failed 3` on every lesson, the strongest evidence the rule produces; a real
store has lessons at `doubted: doubted 1, failed 2` next to trusted ones,
and this run does not say how a model reads that mix. And every doubted
answer in this run came after the model had read eight to ten doubted
lessons in a row, which may have made it more wary of all of them than one
doubted lesson among trusted ones would.

Of the 18 agent runs, 15 made the two tool calls asked for. One made an
extra call to read session messages (there were none), and two wrote their
answer file twice because the first write was short. Two earlier runs
stopped after their two calls with 5 and 6 of 12 answers written; they were
set aside in
[`run/answers-incomplete/`](results/2026-12-20/run/answers-incomplete/) and
the cells were run again. All of it is in
[`tool-use-exceptions.tsv`](results/2026-12-20/tool-use-exceptions.tsv).

## Run it again

The harness is one Perl script with no dependencies outside core Perl. It
does not call a model; the agents and the judge are run by hand.

```bash
cargo build -p memorywhale-cli --bin mw
cd benchmarks/agent_eval/playbook

# 1. Save the lessons and keep what `mw playbook` prints.
perl playbook_eval.pl seed --mw ../../../target/debug/mw --run /tmp/pb/run

# 2. Write the prompts: one for each task set and arm.
perl playbook_eval.pl prompts --run /tmp/pb/run

# 3. Give each prompt to each model, once for every trial. Save each answer
#    as /tmp/pb/run/answers/<set>.<arm>.<model>.t<trial>.md

# 4. Mix one trial's answers into a sheet for the judge, for each set.
perl playbook_eval.pl sheets --run /tmp/pb/run --judge /tmp/pb/judge --trial 1

# 5. Give each sheet to the judge. Save its lines as
#    /tmp/pb/judge/verdicts/<set>.t<trial>.md

# 6. Print the tables.
perl playbook_eval.pl tally --run /tmp/pb/run --judge /tmp/pb/judge
```

To print the tables above from the saved run:

```bash
perl playbook_eval.pl tally --run results/2026-12-15/run --judge results/2026-12-15/judge
```

The fourth arm, **doubted**, is the stale arm's lessons with evidence against
each in the store, so its line in the block ends with `doubted: failed 3`
([lesson evidence](../../../docs/reference/lesson-evidence.md)). `seed`
writes that evidence with `sqlite3` and stops if any lesson in the block is
not doubted. The three steps run by hand are the same.

`seed` clears `CLAUDECODE` and `CODEX_THREAD_ID` for the commands it runs.
With either set, `mw remember` records the lesson as an agent's and its line
in the block reads "written by agent" instead of "written by a person".
`seed` stops if that happens.

| In `results/2026-12-15/` | What it is |
|---|---|
| `run/blocks/` | What `mw playbook` printed for each store, its `--explain` output, and which tasks' lessons fit. |
| `run/prompts/` | Exactly what each agent was given. |
| `run/answers/` | Every answer, as the agent wrote it. |
| `judge/sheets/` | What the judge was given. |
| `judge/key/` | Which arm and model each letter was. The judge did not see this. |
| `judge/verdicts/` | What the judge wrote. |
| `judge/results.md` | The tables, as `tally` printed them. |
