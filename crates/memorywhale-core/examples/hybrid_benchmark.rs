//! Fixed retrieval cases. The default uses no network or user store. Fixture vectors
//! model lexical misses and semantic collisions, not a measured embedding model.
use chrono::DateTime;
use memorywhale_core::{
    embed::Embedder,
    engine::{BuiltinEngine, MemoryEngine, SEMANTIC_MATCH_FLOOR},
    scorer,
    sqlite::{decode_id, load_memories},
    Query, Weights,
};
use rusqlite::Connection;
use std::sync::Arc;

struct Fixture;
impl Embedder for Fixture {
    fn name(&self) -> &str {
        "offline-concepts"
    }
    fn embed(&self, text: &str) -> anyhow::Result<Vec<f32>> {
        let text = text.to_lowercase();
        let mut v: Vec<f32> = [
            ["fetch", "download"],
            ["login", "authenticate"],
            ["compile", "build"],
            ["deploy", "publish"],
            ["resolver", "dns"],
            ["timeout", "deadline"],
        ]
        .iter()
        .map(|pair| {
            if pair.iter().any(|s| text.contains(s)) {
                1.0
            } else {
                0.0
            }
        })
        .collect();
        // Shared background dimension simulates weak unrelated similarities.
        if v.iter().all(|x| *x == 0.0) {
            v.push(1.0);
        } else {
            v.push(0.2);
        }
        Ok(v)
    }
}

// Materialize vectors once so all modes get the same input, and failures
// cannot silently change an embedding run into a lexical benchmark.
struct Frozen(std::collections::HashMap<String, Vec<f32>>);
impl Embedder for Frozen {
    fn name(&self) -> &str {
        "frozen"
    }
    fn embed(&self, text: &str) -> anyhow::Result<Vec<f32>> {
        self.0
            .get(text)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("missing benchmark vector"))
    }
}

fn main() -> anyhow::Result<()> {
    let db = Connection::open_in_memory()?;
    db.execute_batch("CREATE TABLE command_runs(id INTEGER PRIMARY KEY,command TEXT,argv_json TEXT DEFAULT '[]', notes TEXT DEFAULT '',stderr TEXT DEFAULT '',exit_code INTEGER,created_at TEXT DEFAULT '2026-01-01T00:00:00Z',repository_name TEXT);
    INSERT INTO command_runs(id,command,exit_code,repository_name) VALUES
    (1,'fetch timeout',1,'atlas'),(2,'fetch timeout',1,'boreal'),
    (3,'login',1,'atlas'),(4,'login',0,'atlas'),
    (5,'compile E0308',1,'atlas'),(6,'compile E0716',1,'atlas'),
    (7,'deploy',7,'atlas'),(8,'deploy',28,'boreal'),
    (9,'resolver',1,'atlas');")?;
    let now = DateTime::from_timestamp(1767225600, 0).unwrap();
    let memories = load_memories(&db)?;
    // One relevant row per positive case. Zero means abstain.
    let cases = [
        ("atlas fetch", 1),
        ("boreal fetch", 2),
        ("login failed", 3),
        ("login passed", 4),
        ("compile E0308", 5),
        ("compile E0716", 6),
        ("E0716", 6),
        ("E0308", 5),
        ("deploy exit:7", 7),
        ("deploy exit:28", 8),
        ("dns", 9),
        ("atlas download deadline", 1),
        ("boreal download deadline", 2),
        ("authenticate passed", 4),
        ("boreal publish", 8),
        ("volcano", 0),
        ("atlas pottery", 0),
        ("exit:28 snow", 0),
    ];
    let source: Box<dyn Embedder> = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => Box::new(Fixture),
        [flag] if flag == "--ollama" => {
            Box::new(memorywhale_core::embed::OllamaEmbedder::default())
        }
        _ => anyhow::bail!("usage: hybrid_benchmark [--ollama]"),
    };
    println!("vectors: {}", source.name());
    let mut inputs = std::collections::HashMap::new();
    for text in memories
        .iter()
        .map(|m| m.text.as_str())
        .chain(cases.iter().map(|c| c.0))
    {
        if !inputs.contains_key(text) {
            inputs.insert(text.to_owned(), source.embed(text)?);
        }
    }
    let lexical = BuiltinEngine::new(memories.clone());
    let context = BuiltinEngine::new(memories.clone()).with_store_context(&db);
    // Context-aware engines embed only content, never explicit local hints.
    for (text, _) in cases {
        let query = Query::new(text, now);
        let content = context.content_query(&query);
        if !content.text.is_empty() && !inputs.contains_key(&content.text) {
            inputs.insert(content.text.clone(), source.embed(&content.text)?);
        }
    }
    let vectors = Arc::new(Frozen(inputs));
    let hybrid = BuiltinEngine::new(memories.clone()).with_embedder(vectors.clone())?;
    let combined = BuiltinEngine::new(memories)
        .with_store_context(&db)
        .with_embedder(vectors.clone())?;
    println!("mode\ttop1\trecall@3\tMRR\tcorrect abstentions");
    for (name, engine) in [
        ("lexical", Some(&lexical)),
        ("context", Some(&context)),
        ("cosine", None),
        ("hybrid", Some(&hybrid)),
        ("combined", Some(&combined)),
    ] {
        let (mut top, mut recall, mut rr, mut abstain) = (0, 0, 0.0, 0);
        let positives = cases.iter().filter(|(_, id)| *id != 0).count();
        for (text, expected) in cases {
            let q = Query::new(text, now);
            let hits = if let Some(e) = engine {
                e.retrieve_matches(&q, usize::MAX)
            } else {
                // Former embedded path, using the same weights and cutoff.
                let v = vectors.embed(text)?;
                let mut hits: Vec<_> = hybrid
                    .memories
                    .iter()
                    .map(|m| scorer::score(m, &q, &Weights::default(), Some(&v)))
                    .filter(|h| {
                        h.signals
                            .iter()
                            .any(|s| s.name == "similarity" && s.score > SEMANTIC_MATCH_FLOOR)
                    })
                    .collect();
                hits.sort_by(|a, b| b.score.total_cmp(&a.score));
                hits
            };
            if expected == 0 {
                abstain += usize::from(hits.is_empty());
            } else if let Some(i) = hits
                .iter()
                .position(|h| decode_id(h.memory.id).1 == expected)
            {
                top += usize::from(i == 0);
                recall += usize::from(i < 3);
                rr += 1.0 / (i + 1) as f64;
            }
        }
        println!(
            "{name}\t{top}/{positives}\t{recall}/{positives}\t{:.3}\t{abstain}/{}",
            rr / positives as f64,
            cases.len() - positives
        );
        if name == "combined" && source.name() == "offline-concepts" {
            anyhow::ensure!(
                top >= 13 && recall == positives && abstain == cases.len() - positives,
                "fixed hybrid retrieval regression"
            );
        }
    }
    Ok(())
}
