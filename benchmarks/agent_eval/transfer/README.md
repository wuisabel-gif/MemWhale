# Can a small local model use another client's memory?

Run from the repository root with Python 3.10+ and matching `mw` and `mw-mcp` binaries on PATH. Override the binaries with `--mw PATH --mcp PATH` if needed.

```sh
python3 -m unittest discover -s benchmarks/agent_eval/transfer
python3 benchmarks/agent_eval/transfer/transfer.py
```

The second command checks retrieval offline. For each of eight synthetic projects a simulated Claude client writes three notes through the actual MCP server. A simulated Rho client searches the same workspace. The script checks that pending notes stay hidden, approves the synthetic records with the CLI, then asks for the first sidebar page again. It uses the saved outdated note's ID with `mw memory stale` and checks that it disappears on the next search. Each task has its own temporary home, working directory and data store.

For inference, start a local Ollama server with `qwen2.5:0.5b` already installed. The runner contacts loopback only. Use `--port` for another local port or `--model` to select a different installed local tag. The runner checks the local model list and never downloads models.

```sh
python3 benchmarks/agent_eval/transfer/transfer.py --ollama
```

The model answers each four-choice question in three conditions.

| Condition | Context |
|---|---|
| Cold | No project notes |
| Memory | Snippets from the first approved search, including a current convention, a retired value and an unrelated note |
| Curated | Snippets from the search after retiring the outdated note in the store |

The script rotates the condition order across tasks. Each answer letter is correct twice. The prompt format, seed, temperature and generation limit stay fixed. Missing answers stay missing. Unknown snippets stop the run. Only the exact uppercase letter scores after trimming whitespace. Generated text is never executed.

Each JSON line records one task, followed by a summary of counts out of eight. Offline results track current-note retrieval before and after curation and how often the retired value appeared before curation. Inference adds raw answers, correctness, prompt characters, wall seconds per model call and Ollama's token counts when available. Time can include model startup. Retrieval, approval and retirement are outside that timer. The summary gives correct answers, invalid replies and choices matching the retired value for each condition. Matching that value can happen by chance, including in the cold condition.

## Compare against another local model

For a paired comparison, specify two distinct tags already installed on your local Ollama server. Replace the example tags with yours.

```sh
python3 benchmarks/agent_eval/transfer/transfer.py --ollama \
  --model qwen2.5:0.5b --compare-model qwen2.5:7b
```

The reference model receives the same cold prompt as the first model on every task. It never receives memory snippets. The runner groups the eight reference calls first to avoid repeated model loads. The three conditions for the first model rotate as usual, for 32 calls in total. The runner checks both tags before starting. An unavailable model stops the run.

Read `reference` as the number of correct cold answers from the reference model. Each entry in `vs_reference` compares one condition of the first model against that same reference on the same eight questions. A win means only the first model answered correctly, a loss means only the reference did, and a tie means both were correct or both were wrong. An invalid answer counts as wrong.

The `costs` entry sums input tokens, output tokens and wall seconds separately for each condition. A missing counter makes that total `null`. Different tokenizers can count the same text differently, and switching models can add load time. These measurements describe local inference work and do not estimate a bill.

This is a small synthetic test of carrying a project convention across simulated client identities. It cannot establish performance on real debugging tasks or satisfy the separate [release evidence gate](../../release_gate/README.md).

## Small-model pilot

In one [local run](qwen-pilot.jsonl) with MemoryWhale 0.44.0 and Ollama 0.30.11,
simulated Claude and Rho clients shared a temporary store. Each question had
four choices. The runner used Qwen 2.5 0.5B (`a8b0c5157701`) and 1.5B
(`65ec06548149`). The input token counts cover all eight questions per row.

| Model | Notes | Correct | Picked the old value | Input tokens |
|---|---|---:|---:|---:|
| 0.5B | None | 2/8 | 3 | 565 |
| 0.5B | Approved, including obsolete advice | 6/8 | 2 | 722 |
| 0.5B | After marking obsolete advice stale | 6/8 | 1 | 655 |
| 1.5B | None | 1/8 | 4 | 565 |

The smaller model with approved notes got five questions right that the
larger model without notes missed. A cold model has no way to know the
invented conventions, so the useful comparison is the same model with and
without evidence. Retiring a note reduced prompt size here without changing
the total score. This sample cannot establish a general advantage on coding
tasks. Wall times include model startup and concurrent builds.
