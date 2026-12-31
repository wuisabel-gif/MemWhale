# MemoryWhale benchmarks

Evidence that the memory is worth having: it finds the right past memory, and
that memory changes whether a coding agent solves the failure. The table covers offline checks and model experiments.

| Eval | Question | Deterministic? | Headline |
|---|---|---|---|
| [Retrieval quality](BENCHMARKS.md) | Does the scorer rank the right memory? | ✅ yes | Wins the intent set 0.78 vs 0.44 (keyword) |
| [Hybrid retrieval](HYBRID.md) | Can search distinguish similar commands? | Fixed vectors or local Ollama | Compares five ranking modes |
| [Memory shortcut](SHORTCUT_EVAL.md) | Is a recurring failure's fix retrievable? | ✅ yes | Fix surfaced for ~95% of recurring failures |
| [Agent eval](agent_eval/AGENT_EVAL.md) | Does having the memory help an agent solve it? | ❌ LLM-driven | Project-specific fixes: 25% cold → 96% with memory |
| [Playbook eval](agent_eval/playbook/PLAYBOOK_EVAL.md) | Does a block of a repository's lessons help before the task is known, and what does a stale one cost? | ❌ LLM-driven | Applied 102 of 102 times when the lesson fit; a stale block took textbook fixes from ~77% to ~23% |

## 1. Retrieval quality — [`BENCHMARKS.md`](BENCHMARKS.md)

Offline, deterministic, byte-reproducible. Ranks the explainable `BuiltinEngine`
against a plain keyword baseline and stock SQLite FTS5 over two blind-labeled gold
sets — one pure *term-overlap*, one *intent* (recency/importance/tags decide the
answer, not wording).

```bash
cargo run -p memorywhale-core --example benchmark -- benchmarks/
```

Each system wins the set it's built for: lexical baselines win pure text-match;
the blended engine wins intent (**recall@1 0.78 vs 0.44 keyword / 0.42 fts5**).
Full tables and the honest misses are in the file.

## 2. Memory shortcut — [`SHORTCUT_EVAL.md`](SHORTCUT_EVAL.md)

Offline, deterministic. Over a set of recurring failures whose fix is already in
memory, measures whether the real `mw-mcp` tool paths (`similar_failures`,
`search_memory`) surface the fix. Headline: **the known fix is surfaced for ~95%
of recurring failures** (combined@5); the cold-agent baseline is 0 by
construction. It's a retrieval *ceiling*, not an agent solve-rate — that's eval 3.

## 3. Agent eval — [`agent_eval/AGENT_EVAL.md`](agent_eval/AGENT_EVAL.md)

**LLM-driven, non-deterministic, synthetic tasks** — a controlled demonstration,
not a field measurement (read the caveats in the file). Runs a model as the
agent-under-test, with vs. without the relevant memory injected, and judges the
proposed fix against the gold resolution.

| task set | cold | with memory | delta |
|---|---|---|---|
| common/textbook errors | 94% | 100% | +6 pts |
| **project-specific fixes** | **25%** | **96%** | **+71 pts** |

The contrast is the point: memory is negligible on errors a model already knows,
and decisive on the project-specific gotchas that dominate real debugging.

### Carry a project convention between clients

The [transfer experiment](agent_eval/transfer/README.md) starts two separate
MCP sessions and tests a small local model on eight synthetic project
conventions. Compare answers with no notes, approved notes and notes after
retiring an outdated value. The test uses actual retrieval and never runs
a model-generated command.

## Reading the results together

Evals 2 and 3 compose into the end-to-end story: the fix is *retrievable* ~95% of
the time, and once retrieved the agent *applies* it (96% vs 25% cold on
project-specific failures). Eval 1 is the regression guard underneath — it keeps
the ranking honest whenever the scorer changes.

## 4. LongMemEval retrieval: [`longmemeval/`](longmemeval/README.md)

**Public questions and labels.** Session-level retrieval on the
[LongMemEval](https://github.com/xiaowu0162/LongMemEval) `_s` set (470
questions), deterministic and offline. Plain BM25 ranks better than the default
blend in 0.13 (NDCG@10 0.901 vs 0.802), all of it from the recency signal.
Query-aware recency (unreleased) raises the default to 0.883.

## 5. Terminal-Bench (planned): [`terminal_bench/`](terminal_bench/README.md)

**Public tasks, public grading.** Runs Claude Code on
[Terminal-Bench](https://www.tbench.ai) through its official Harbor harness,
once alone and once with MemoryWhale carried across tasks. We did not write the
tasks or the verifiers. Harness verified in small pilots ([report](terminal_bench/PILOT.md)); no score yet.

## 6. Playbook eval: [`agent_eval/playbook/`](agent_eval/playbook/PLAYBOOK_EVAL.md)

**LLM-driven, non-deterministic, synthetic tasks**, like the agent eval, and
with the same caveats. Instead of the one right memory, the agent gets every
lesson of a repository in the block `mw playbook` prints, before it knows the
task. Two models, three trials, a third model as judge.

| | small model | large model |
|---|---|---|
| project-specific fixes, cold → playbook | 19% → 69% | 31% → 67% |
| project conventions, cold → playbook | 0% → 75% | 0% → 75% |
| textbook errors, cold → out-of-date playbook | 79% → 21% | 75% → 25% |

A lesson that fit in the block was applied 102 times out of 102; the misses
are lessons the default size limit left out. An out-of-date lesson was
followed 53% to 100% of the time. The agents could not look at a repository,
which flatters the first two rows and is the worst case for the third.
