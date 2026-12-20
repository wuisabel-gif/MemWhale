# Lesson evidence

A saved lesson is as right as the person who saved it was on that day. The
store already records what happened around each lesson afterwards; `mw memory
evidence` shows it, so you can weigh a lesson before an agent follows it.

```bash
mw memory evidence            # every lesson, newest first
mw memory evidence 12         # one lesson
mw memory evidence --json     # the same as data
```

Each line carries six counts and one word:

```text
#12 trusted     helpful 3 doubted 0 quoted 4 worked 3 failed 0 delivered 7  [active] run the migration before the tests
```

## The counts

| Count | Where it comes from | What it means |
| --- | --- | --- |
| helpful | `mw feedback add <memory-id> helpful`, not undone | a person said it helped |
| doubted | feedback `irrelevant`, `outdated`, or `contradicted`, not undone | a person said it did not |
| quoted | the recall notes, pre-run warnings, and stops that quoted this lesson | an agent was shown it at a failure |
| worked | of those, the ones followed by success | the quote was followed by the fix running and the failing program passing (a note), the warned program passing within five runs (a warning), or the next command passing (a stop) |
| failed | of those, the ones that were acted on and still did not pass in the window | followed, did not help |
| delivered | times a playbook handed the lesson to an agent at task start | handed over, nothing more |

The outcome rules are the ones `mw doctor` and `mw recall` already use. A
retry that passed without the quoted fix being run is not credited to the
lesson, and a quote whose window has not closed yet is neither worked nor
failed. A delivery is never evidence: it says the agent was given the lesson,
not that it used it.

## The verdict

One word, so nobody averages it into a number. Observations are helpful,
doubted, worked, and failed; deliveries do not count.

| Word | Rule |
| --- | --- |
| no evidence | no observations |
| thin | one or two observations |
| trusted | three or more, and helpful + worked is at least twice doubted + failed |
| doubted | three or more, and doubted + failed is at least helpful + worked |
| mixed | three or more, neither of the above |

Most lessons in a store of ordinary age say `no evidence` or `thin`. That is
the honest answer, not a defect: a lesson earns a verdict by being quoted at
failures and by people marking it.

## What it does not do

The verdict changes nothing. Pending, stale, superseded, and temporary lessons
are listed with their state so their history can be read, but no lesson is
shown, hidden, ranked, or retired because of its verdict. `mw playbook` keeps
its own order (negative feedback leaves a lesson out; nothing else moves one),
and `mw search` ranks as before. `mw memory suggest` lists the lessons in
use whose verdict is `doubted`, so they are not forgotten. To act on what you
see:

| To | Run |
| --- | --- |
| Retire a lesson that is no longer true | `mw memory stale <id>` |
| Replace it with a corrected one | `mw memory supersede <old-id> <new-id>` |
| Record your own judgment | `mw feedback add <memory-id> helpful` or `outdated` |

`<memory-id>` is the number `mw search` prints beside the lesson: for a lesson
that is 3,000,000,000 plus the number after `#`.

## Worked example

A store with four lessons:

```text
#9  no evidence helpful 0 doubted 0 quoted 0 worked 0 failed 0 delivered 12 [active] ...
#7  thin        helpful 1 doubted 0 quoted 1 worked 0 failed 0 delivered 0  [active] ...
#5  doubted     helpful 0 doubted 2 quoted 3 worked 0 failed 2 delivered 4  [stale]  ...
#2  trusted     helpful 2 doubted 0 quoted 5 worked 4 failed 1 delivered 9  [active] ...
```

Lesson 9 has been handed to agents twelve times and nothing is known about
it. Lesson 7 has one thumbs-up and one quote whose window is still open.
Lesson 5 was retired after two people marked it outdated and two agents that
acted on it still failed. Lesson 2 earned its place: five quotes, four of them
followed by the program passing.
