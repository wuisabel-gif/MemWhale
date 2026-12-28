# Hybrid retrieval

Run from the workspace root. The first command uses fixed vectors and an in-memory SQLite database. The optional second run needs a local Ollama server with `nomic-embed-text` installed.

```sh
cargo run --locked -p memorywhale-core --features embeddings --example hybrid_benchmark
cargo run --locked -p memorywhale-core --features embeddings --example hybrid_benchmark -- --ollama
```

The [fixture](../crates/memorywhale-core/examples/hybrid_benchmark.rs) has nine synthetic command records, 15 queries with one expected record each and three unrelated queries. It includes duplicate commands in different projects, outcomes, compiler codes and paraphrases. Each run embeds unique texts once and reuses the vectors across modes. No user history is loaded.

The lexical baseline uses BM25 with the engine's overlap floor. Context adds a ranking signal for matching local metadata. Hybrid combines keyword and cosine scores, keeping the stronger one and filling half the remaining gap in proportion to the weaker one. Exact score ties favor stronger keyword evidence. Combined applies both changes. Metadata alone cannot qualify a hit.

Top 1 and recall at 3 count positive queries where the expected record is first or in the first three. Mean reciprocal rank (MRR) averages the reciprocal position over all positives with zero for misses. Abstentions count unrelated queries returning no results.

## Results

| Mode | Fixed top 1 | Fixed recall at 3 | Fixed MRR | Ollama top 1 | Ollama recall at 3 | Ollama MRR |
|---|---:|---:|---:|---:|---:|---:|
| Lexical | 7 | 10 | 0.567 | 7 | 10 | 0.567 |
| Lexical + context | 10 | 10 | 0.667 | 10 | 10 | 0.667 |
| Cosine | 6 | 13 | 0.633 | 7 | 10 | 0.567 |
| Hybrid | 9 | 15 | 0.800 | 7 | 10 | 0.567 |
| Hybrid + context | 13 | 15 | 0.933 | 10 | 10 | 0.667 |

All modes abstained on all three unrelated queries. The local model run showed a gain from context alone. Hybrid scoring added no further gain on those queries. The fixed vectors encode selected synonyms by construction, so their results test ranking behavior and cannot predict accuracy on real histories. Ollama results can vary by model revision.

CI checks the combined fixed run for at least 13 first-place results, all 15 in the first three and all three abstentions.
