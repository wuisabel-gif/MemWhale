use memorywhale_core::{
    engine::{BuiltinEngine, MemoryEngine},
    sqlite::{decode_id, load_memories},
    Query, Ranking,
};
use rusqlite::Connection;

fn store() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        "
        CREATE TABLE sessions(id INTEGER PRIMARY KEY, notes TEXT, transcript TEXT,
            started_at TEXT DEFAULT '2026-01-01T00:00:00Z', project TEXT);
        INSERT INTO sessions(id,notes,transcript,project) VALUES
            (10,'','migration','north'),(20,'','migration','south');
        CREATE TABLE command_runs(id INTEGER PRIMARY KEY, command TEXT,argv_json TEXT DEFAULT '[]',
            notes TEXT DEFAULT '',stderr TEXT DEFAULT '',exit_code INTEGER,
            created_at TEXT DEFAULT '2026-01-01T00:00:00Z',repository_name TEXT);
        INSERT INTO command_runs(id,command,exit_code,repository_name) VALUES
            (1,'compile',1,'north'), (2,'compile',28,'south'), (3,'compile',NULL,'/private/secret');
        CREATE TABLE bookmarks(id INTEGER PRIMARY KEY,label TEXT,session_id INTEGER,
            created_at TEXT DEFAULT '2026-01-01T00:00:00Z');
        INSERT INTO bookmarks(id,label,session_id) VALUES (4,'rollout',10),(5,'rollout',20);
    ",
    )
    .unwrap();
    db
}

fn query(text: &str) -> Query {
    Query::new(
        text,
        chrono::DateTime::from_timestamp(1767225600, 0).unwrap(),
    )
}

#[test]
fn project_session_and_failure_break_ties_without_changing_the_record() {
    let db = store();
    let engine = BuiltinEngine::new(load_memories(&db).unwrap()).with_store_context(&db);
    for (text, expected) in [
        ("south compile", 2),
        ("compile exit:28", 2),
        ("project:SOUTH migration", 20),
        ("rollout session:20", 5),
    ] {
        for mode in [Ranking::Default, Ranking::Bayesian] {
            let q = query(text).with_ranking(mode);
            let hits = engine.retrieve_matches(&q, 1);
            let hit = &hits[0];
            assert_eq!(decode_id(hit.memory.id).1, expected, "{text}");
            assert!(hit.signals.iter().any(|s| s.name == "context"));
            assert_eq!(engine.explain(hit.memory.id, &q).unwrap().score, hit.score);
            assert!(!serde_json::to_string(hit).unwrap().contains("south"));
        }
    }
    assert!(engine
        .retrieve_matches(&query("south volcano"), 10)
        .is_empty());
    for s in ["compile secret", "compile failed"] {
        let hits = engine.retrieve_matches(&query(s), 10);
        let unknown = hits.iter().find(|m| decode_id(m.memory.id).1 == 3).unwrap();
        assert!(!unknown.signals.iter().any(|s| s.name == "context"));
    }
}

#[test]
fn hints_never_match_tags_or_body_words_on_their_own() {
    let db = store();
    let engine = BuiltinEngine::new(load_memories(&db).unwrap());
    // Without store context, session:20 retains the original lexical behavior.
    assert!(!engine.retrieve_matches(&query("session:20"), 10).is_empty());
    let engine = engine.with_store_context(&db);
    assert!(!engine.retrieve_matches(&query("  "), 10).is_empty());
    for text in [
        "volcano session:20",
        "session:20",
        "session:999 volcano",
        "project:migration volcano",
        "project:south exit:28 SESSION:20!",
    ] {
        assert!(
            engine.retrieve_matches(&query(text), 10).is_empty(),
            "{text}"
        );
    }
    let hits = engine.retrieve_matches(&query("rollout session:20"), 10);
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|hit| hit.memory.text.contains("rollout")));
    assert_eq!(decode_id(hits[0].memory.id).1, 5);
}

#[test]
fn context_cannot_restore_filtered_rows_or_follow_a_bookmark_into_another_session() {
    let db = store();
    let mut memories = load_memories(&db).unwrap();
    memories.retain(|m| decode_id(m.id).1 == 5);
    let engine = BuiltinEngine::new(memories).with_store_context(&db);
    let hits = engine.retrieve_matches(&query("south rollout"), 10);
    assert_eq!(hits.len(), 1);
    assert!(!hits[0].signals.iter().any(|s| s.name == "context"));
    assert!(engine
        .retrieve_matches(&query("south compile"), 10)
        .is_empty());
}

#[cfg(feature = "embeddings")]
#[test]
fn exact_keywords_survive_weak_vectors_and_the_floor_still_applies_to_other_rows() {
    use memorywhale_core::embed::Embedder;
    struct Weak;
    impl Embedder for Weak {
        fn name(&self) -> &str {
            "weak"
        }
        fn embed(&self, text: &str) -> anyhow::Result<Vec<f32>> {
            assert!(!text.contains("/private/secret"));
            assert!(!text.is_empty());
            assert!(!text.contains(':'), "hint reached embedding input: {text}");
            if text == "offline" {
                anyhow::bail!("offline")
            }
            Ok(if text == "compile" || text == "volcano" {
                vec![0.0, 1.0]
            } else {
                vec![1.0, 0.0]
            })
        }
    }
    let db = store();
    let engine = BuiltinEngine::new(load_memories(&db).unwrap())
        .with_store_context(&db)
        .with_embedder(std::sync::Arc::new(Weak))
        .unwrap();
    assert!(engine.retrieve_matches(&query("exit:28"), 10).is_empty());
    let q = query("compile project:south exit:28 session:20");
    let hits = engine.retrieve_matches(&q, 10);
    assert_eq!(hits.len(), 3);
    assert!(hits[0]
        .signals
        .iter()
        .any(|s| s.detail.contains("hybrid") && s.detail.contains("BM25")));
    assert_eq!(
        hits[0].score,
        engine.explain(hits[0].memory.id, &q).unwrap().score
    );
    assert!(engine.retrieve_matches(&query("volcano"), 10).is_empty());
    assert!(engine.retrieve_matches(&query("offline"), 10).is_empty());
}
