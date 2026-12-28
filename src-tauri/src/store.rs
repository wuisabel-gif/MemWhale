//! What the desktop app reads from the shared store: the same SQLite file the
//! CLI and the agent hooks write. Every string that came from a capture is
//! redacted again before it reaches the window.

use crate::AppState;
use chrono::Utc;
use memorywhale_cli::{redact, RecallEvent, RecallStats};
use memorywhale_core::engine::MemoryEngine;
use memorywhale_core::provenance;
use rusqlite::{params, Connection};
use serde::Serialize;

type Res<T> = Result<T, String>;

fn db(state: &AppState) -> Res<std::sync::MutexGuard<'_, Connection>> {
    state
        .db
        .lock()
        .map_err(|_| "database lock poisoned".to_string())
}

fn sql_err(e: rusqlite::Error) -> String {
    e.to_string()
}

/// Open the store the CLI uses (creating it on a fresh machine, private to
/// this user) and add the app's embedding cache.
pub fn open() -> Res<Connection> {
    let path = memorywhale_cli::database_path()?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
        memorywhale_cli::restrict_path_permissions(dir, true)?;
    }
    let conn = memorywhale_cli::storage::open_path(&path)?;
    memorywhale_cli::restrict_path_permissions(&path, false)?;
    // Semantic search caches Ollama vectors here; the CLI never reads it.
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS memory_embeddings (
            memory_id INTEGER NOT NULL,
            model TEXT NOT NULL,
            text_hash TEXT NOT NULL,
            vec BLOB NOT NULL,
            PRIMARY KEY (memory_id, model)
        );",
    )
    .map_err(sql_err)?;
    Ok(conn)
}

// ── Overview ─────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct Overview {
    commands: i64,
    failures: i64,
    sessions: i64,
    lessons: i64,
    pending_lessons: i64,
    /// Commands per agent label (`terminal` for a person at a prompt).
    agents: Vec<(String, i64)>,
    recall: RecallStats,
    store: String,
}

fn overview_of(conn: &Connection) -> Res<Overview> {
    let count = |sql: &str| {
        conn.query_row(sql, [], |r| r.get::<_, i64>(0))
            .map_err(sql_err)
    };
    let rows = conn
        .prepare("SELECT agent, COUNT(*) FROM command_runs GROUP BY agent")
        .map_err(sql_err)?
        .query_map([], |r| {
            Ok((r.get::<_, Option<String>>(0)?, r.get::<_, i64>(1)?))
        })
        .map_err(sql_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(sql_err)?;
    let mut agents: Vec<(String, i64)> = Vec::new();
    for (agent, n) in rows {
        let label = provenance::label(agent.as_deref());
        match agents.iter_mut().find(|(l, _)| l == label) {
            Some((_, total)) => *total += n,
            None => agents.push((label.to_string(), n)),
        }
    }
    agents.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(Overview {
        commands: count("SELECT COUNT(*) FROM command_runs")?,
        failures: count("SELECT COUNT(*) FROM command_runs WHERE exit_code <> 0")?,
        sessions: count("SELECT COUNT(*) FROM sessions")?,
        lessons: count("SELECT COUNT(*) FROM bookmarks")?,
        pending_lessons: count(
            "SELECT COUNT(*) FROM bookmarks WHERE approved = 0 AND status = 'active'
             AND (expires_at IS NULL OR julianday(expires_at) > julianday('now'))",
        )?,
        agents,
        recall: memorywhale_cli::recall_stats(conn),
        store: memorywhale_cli::database_path()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
    })
}

#[tauri::command]
pub fn overview(state: tauri::State<AppState>) -> Res<Overview> {
    overview_of(&*db(&state)?)
}

/// A note or warning plus the program it was about (`cargo build`), which
/// reads better than an agent's whole one-off command line.
#[derive(Debug, Serialize)]
pub struct Event {
    #[serde(flatten)]
    pub event: RecallEvent,
    pub stem: String,
}

/// The newest `limit` notes and warnings, redacted, each with its program.
pub(crate) fn events(conn: &Connection, limit: usize) -> Res<Vec<Event>> {
    let mut stem_of = conn
        .prepare(
            "SELECT mw_stem(r.argv_json) FROM recall_hints h
             JOIN command_runs r ON r.id = h.run_id WHERE h.id = ?1",
        )
        .map_err(sql_err)?;
    memorywhale_cli::recall_history(conn, limit)?
        .into_iter()
        .map(|mut event| {
            event.command = redact(&event.command);
            event.text = event.text.as_deref().map(redact);
            let stem: String = stem_of
                .query_row([event.id], |r| r.get(0))
                .unwrap_or_default();
            Ok(Event {
                stem: redact(&stem),
                event,
            })
        })
        .collect()
}

/// Every note and warning an agent was shown, newest first, with its outcome.
#[tauri::command]
pub fn recall_history(state: tauri::State<AppState>, limit: Option<usize>) -> Res<Vec<Event>> {
    events(&*db(&state)?, limit.unwrap_or(100))
}

// ── Command runs ─────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct Run {
    id: i64,
    command: String,
    cwd: Option<String>,
    agent: &'static str,
    exit_code: Option<i64>,
    created_at: String,
    notes: String,
}

#[derive(Debug, Serialize)]
pub struct RunDetail {
    run: Run,
    stdout: String,
    stderr: String,
    /// The next runs in the same directory: often the fix.
    next: Vec<Run>,
}

const RUN_COLUMNS: &str = "id, command, argv_json, cwd, agent, exit_code, created_at, notes";

fn to_run(r: &rusqlite::Row<'_>) -> rusqlite::Result<Run> {
    let command: String = r.get(1)?;
    let argv_json: String = r.get(2)?;
    let full = serde_json::from_str::<Vec<String>>(&argv_json)
        .ok()
        .filter(|argv| !argv.is_empty())
        .map(|argv| argv.join(" "))
        .unwrap_or(command);
    Ok(Run {
        id: r.get(0)?,
        command: redact(&full),
        cwd: r.get(3)?,
        agent: provenance::label(r.get::<_, Option<String>>(4)?.as_deref()),
        exit_code: r.get(5)?,
        created_at: r.get(6)?,
        notes: redact(&r.get::<_, String>(7)?),
    })
}

fn runs(conn: &Connection, query: &str, failures_only: bool, limit: usize) -> Res<Vec<Run>> {
    let query = query.trim();
    conn.prepare(&format!(
        "SELECT {RUN_COLUMNS} FROM command_runs
         WHERE (?1 = 0 OR exit_code <> 0)
           AND (?2 = '' OR argv_json LIKE ?3 OR command LIKE ?3 OR notes LIKE ?3
                OR stderr LIKE ?3 OR cwd LIKE ?3)
         ORDER BY created_at DESC, id DESC LIMIT ?4"
    ))
    .map_err(sql_err)?
    .query_map(
        params![failures_only, query, format!("%{query}%"), limit as i64],
        to_run,
    )
    .map_err(sql_err)?
    .collect::<Result<Vec<_>, _>>()
    .map_err(sql_err)
}

/// The last `max` bytes of captured output, cut at a character boundary.
fn tail(text: &str, max: usize) -> &str {
    let mut start = text.len().saturating_sub(max);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

fn detail(conn: &Connection, id: i64) -> Res<RunDetail> {
    let (run, stdout, stderr) = conn
        .query_row(
            &format!("SELECT {RUN_COLUMNS}, stdout, stderr FROM command_runs WHERE id = ?1"),
            [id],
            |r| Ok((to_run(r)?, r.get::<_, String>(8)?, r.get::<_, String>(9)?)),
        )
        .map_err(sql_err)?;
    let next = conn
        .prepare(&format!(
            "SELECT {RUN_COLUMNS} FROM command_runs WHERE id > ?1 AND cwd IS ?2 ORDER BY id LIMIT 5"
        ))
        .map_err(sql_err)?
        .query_map(params![id, run.cwd], to_run)
        .map_err(sql_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(sql_err)?;
    Ok(RunDetail {
        stdout: redact(tail(&stdout, 6000)),
        stderr: redact(tail(&stderr, 6000)),
        run,
        next,
    })
}

#[tauri::command]
pub fn list_runs(
    state: tauri::State<AppState>,
    query: Option<String>,
    failures_only: Option<bool>,
    limit: Option<usize>,
) -> Res<Vec<Run>> {
    runs(
        &*db(&state)?,
        query.as_deref().unwrap_or(""),
        failures_only.unwrap_or(false),
        limit.unwrap_or(200),
    )
}

#[tauri::command]
pub fn run_detail(state: tauri::State<AppState>, id: i64) -> Res<RunDetail> {
    detail(&*db(&state)?, id)
}

// ── Lessons ──────────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct Lesson {
    id: i64,
    label: String,
    created_at: String,
    approved: bool,
    status: String,
    provenance: String,
    proposed_by: Option<String>,
    evidence: String,
    observations: Option<memorywhale_cli::LessonEvidence>,
    revision: String,
}

// Use the same snapshot for display and for the optimistic concurrency check.
// Never send raw labels, unredacted agent names or workspace paths to the window.
const LESSON_SELECT: &str =
    "SELECT id, label, created_at, author_kind, author_name, source_session_id, approved,
            CASE WHEN status = 'active' AND expires_at IS NOT NULL
                     AND COALESCE(julianday(expires_at) > julianday('now'), 0) = 0
                 THEN 'expired' ELSE status END, cwd, expires_at, command_run_id, session_id
     FROM bookmarks";

fn read_lesson(row: &rusqlite::Row<'_>) -> rusqlite::Result<Lesson> {
    use std::hash::{BuildHasher, RandomState};
    use std::sync::OnceLock;
    static KEYS: OnceLock<RandomState> = OnceLock::new();

    let id: i64 = row.get(0)?;
    let label: String = row.get(1)?;
    let created_at: String = row.get(2)?;
    let kind: String = row.get(3)?;
    let name: Option<String> = row.get(4)?;
    let source: Option<i64> = row.get(5)?;
    let approved = row.get::<_, i64>(6)? != 0;
    let status: String = row.get(7)?;
    let revision = KEYS.get_or_init(RandomState::new).hash_one((
        id,
        &label,
        &created_at,
        &kind,
        &name,
        source,
        approved,
        &status,
        row.get::<_, Option<String>>(8)?,
        row.get::<_, Option<String>>(9)?,
        row.get::<_, Option<i64>>(10)?,
        row.get::<_, Option<i64>>(11)?,
    ));
    let safe = |s: &str| redact(&memorywhale_cli::strip_terminal_controls(s));
    let provenance = memorywhale_cli::provenance_label(&kind, name.as_deref(), &created_at, source);
    Ok(Lesson {
        id,
        label: safe(&label),
        provenance: safe(&provenance),
        proposed_by: (kind == "agent").then(|| {
            safe(
                name.as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Unknown agent"),
            )
        }),
        created_at: safe(&created_at),
        approved,
        status,
        revision: format!("{revision:016x}"),
        evidence: String::new(),
        observations: None,
    })
}

fn lessons_of(conn: &Connection, pending: bool) -> Res<Vec<Lesson>> {
    let mut evidence = memorywhale_cli::lesson_evidence(conn)?;
    // Apply the inbox filter before the page limit so an older proposal
    // cannot be buried by 500 recently approved lessons.
    let sql = format!(
        "{LESSON_SELECT} WHERE ?1 = 0 OR (approved = 0 AND status = 'active'
            AND (expires_at IS NULL OR julianday(expires_at) > julianday('now')))
         ORDER BY id DESC LIMIT 500"
    );
    let mut stmt = conn.prepare(&sql).map_err(sql_err)?;
    let mut lessons = stmt
        .query_map([pending], read_lesson)
        .map_err(sql_err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(sql_err)?;
    for lesson in &mut lessons {
        lesson.observations = evidence.remove(&lesson.id);
        if let Some(obs) = &lesson.observations {
            lesson.evidence = obs.summary();
        }
    }
    Ok(lessons)
}

#[tauri::command]
pub fn list_lessons(state: tauri::State<AppState>, pending_only: Option<bool>) -> Res<Vec<Lesson>> {
    lessons_of(&*db(&state)?, pending_only.unwrap_or_default())
}

enum LessonAction<'a> {
    Approve,
    Delete,
    Retire,
    Correct(&'a str),
}

fn change_lesson(
    conn: &mut Connection,
    id: i64,
    revision: &str,
    action: LessonAction<'_>,
) -> Res<()> {
    use memorywhale_cli::{approve_note, mark_note_stale, reject_note, supersede_note};
    const CHANGED: &str =
        "This lesson changed or is no longer active. Refresh and review it again.";
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(sql_err)?;
    let lesson = tx
        .query_row(&format!("{LESSON_SELECT} WHERE id = ?1"), [id], read_lesson)
        .map_err(|_| CHANGED.to_string())?;
    if lesson.revision != revision || lesson.status != "active" {
        return Err(CHANGED.into());
    }
    match action {
        LessonAction::Approve if !lesson.approved => approve_note(&tx, id)?,
        LessonAction::Delete => reject_note(&tx, id)?,
        LessonAction::Retire if lesson.approved => mark_note_stale(&tx, id)?,
        LessonAction::Correct(text) if lesson.approved => {
            let text = memorywhale_cli::strip_terminal_controls(text);
            let text = text.trim();
            if text.is_empty() || text == lesson.label.trim() {
                return Err("Enter a different lesson before saving.".into());
            }
            let clean = memorywhale_cli::sanitize_capture(text);
            if clean != text || text.contains(memorywhale_cli::REDACTED) {
                return Err(
                    "Remove sensitive text or redaction markers and check the lesson length."
                        .into(),
                );
            }
            let cwd: Option<String> = tx
                .query_row("SELECT cwd FROM bookmarks WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .map_err(sql_err)?;
            if !memorywhale_cli::capture_rule_for(cwd.as_deref())
                .mode
                .stores_anything()
            {
                return Err("Capture is off for this lesson’s workspace.".into());
            }
            // Keep original evidence and authorship on the superseded row.
            // The user's correction inherits scope and expiry, never approval from an agent.
            tx.execute(
                "INSERT INTO bookmarks (label, cwd, created_at, author_kind, approved, expires_at)
                 SELECT ?1, cwd, ?2, 'human', 1, expires_at FROM bookmarks WHERE id = ?3",
                params![clean, Utc::now().to_rfc3339(), id],
            )
            .map_err(sql_err)?;
            supersede_note(&tx, id, tx.last_insert_rowid())?;
        }
        _ => return Err(CHANGED.into()),
    }
    tx.commit().map_err(sql_err)
}

#[tauri::command]
pub fn approve_lesson(state: tauri::State<AppState>, id: i64, revision: String) -> Res<()> {
    change_lesson(&mut *db(&state)?, id, &revision, LessonAction::Approve)
}

#[tauri::command]
pub fn delete_lesson(state: tauri::State<AppState>, id: i64, revision: String) -> Res<()> {
    change_lesson(&mut *db(&state)?, id, &revision, LessonAction::Delete)
}

#[tauri::command]
pub fn retire_lesson(state: tauri::State<AppState>, id: i64, revision: String) -> Res<()> {
    change_lesson(&mut *db(&state)?, id, &revision, LessonAction::Retire)
}

#[tauri::command]
pub fn correct_lesson(
    state: tauri::State<AppState>,
    id: i64,
    revision: String,
    text: String,
) -> Res<()> {
    change_lesson(
        &mut *db(&state)?,
        id,
        &revision,
        LessonAction::Correct(&text),
    )
}

/// What "Import my conversations" did, for the Knowledge page.
#[derive(Serialize)]
pub struct KnowledgeImport {
    files: usize,
    messages: usize,
    proposed: usize,
    already_known: usize,
    /// Whether a ChatGPT or Claude chat export was among the sources.
    export_found: bool,
}

/// Read every conversation source on this machine and propose statements
/// from them (see `memorywhale_cli::knowledge`). Nothing is used until the
/// person approves it. Runs off the main thread: a large history takes a
/// while to read.
#[tauri::command(async)]
pub fn knowledge_import(state: tauri::State<AppState>) -> Res<KnowledgeImport> {
    use memorywhale_cli::knowledge;
    let home = knowledge::home().ok_or("could not resolve the home directory")?;
    let paths = knowledge::discover(&home);
    let conn = db(&state)?;
    let mut report = knowledge::ImportReport::default();
    conn.execute_batch("BEGIN").map_err(sql_err)?;
    knowledge::import_paths(&conn, &paths, &mut report)?;
    conn.execute_batch("COMMIT").map_err(sql_err)?;
    Ok(KnowledgeImport {
        files: report.files,
        messages: report.messages,
        proposed: report.proposed_total(),
        already_known: report.already_known,
        export_found: paths.iter().any(|path| {
            path.extension()
                .is_none_or(|ext| ext != "jsonl" && ext != "md")
        }),
    })
}

/// Statements in one state (`proposed` or `approved`), redacted for display.
#[tauri::command]
pub fn knowledge_list(
    state: tauri::State<AppState>,
    status: String,
) -> Res<Vec<memorywhale_cli::knowledge::Memory>> {
    let mut found = memorywhale_cli::knowledge::list(&*db(&state)?, &status, 500)?;
    for memory in &mut found {
        memory.text = redact(&memory.text);
    }
    Ok(found)
}

fn knowledge_decision(decision: &str) -> Res<memorywhale_cli::knowledge::Decision> {
    use memorywhale_cli::knowledge::Decision;
    match decision {
        "approve" => Ok(Decision::Approve),
        "keep" => Ok(Decision::Keep),
        "reject" => Ok(Decision::Reject),
        other => Err(format!("unknown decision {other:?}")),
    }
}

#[tauri::command]
pub fn knowledge_decide(state: tauri::State<AppState>, id: i64, decision: String) -> Res<()> {
    memorywhale_cli::knowledge::decide(&*db(&state)?, id, knowledge_decision(&decision)?)
}

/// One decision for everything still waiting.
#[tauri::command]
pub fn knowledge_decide_all(state: tauri::State<AppState>, decision: String) -> Res<()> {
    let decision = knowledge_decision(&decision)?;
    let conn = db(&state)?;
    for memory in memorywhale_cli::knowledge::list(&conn, "proposed", 100_000)? {
        memorywhale_cli::knowledge::decide(&conn, memory.id, decision)?;
    }
    Ok(())
}

#[tauri::command]
pub fn knowledge_delete(state: tauri::State<AppState>, id: i64) -> Res<()> {
    memorywhale_cli::knowledge::delete(&*db(&state)?, id)
}

/// The context pack of approved, non-private global statements, to paste
/// into an assistant.
#[tauri::command]
pub fn knowledge_pack(state: tauri::State<AppState>) -> Res<String> {
    memorywhale_cli::knowledge::context_pack(
        &*db(&state)?,
        memorywhale_cli::knowledge::Access::default(),
        "desktop",
    )
}

/// Save a lesson as the person at the keyboard; agents see it first when the
/// failure it mentions comes back.
#[tauri::command]
pub fn add_lesson(text: String) -> Res<i64> {
    let text = text.trim();
    if text.is_empty() {
        return Err("A lesson needs some text.".into());
    }
    memorywhale_cli::remember(text, None)
}

// ── Explainable search ───────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
pub struct Signal {
    name: String,
    score: f32,
    applicable: bool,
    detail: String,
}

/// A retrieved memory, where it came from, and why it ranked.
#[derive(Debug, Serialize)]
pub struct SearchHit {
    id: i64,
    /// `command`, `note`, `session`, `conversation`, or `document`.
    source: &'static str,
    /// The row id in that source, e.g. the command run to open.
    row_id: i64,
    text: String,
    score: u32,
    reasons: Vec<String>,
    signals: Vec<Signal>,
    created_at: String,
    agent: &'static str,
}

fn to_hit(sm: &memorywhale_core::ScoredMemory) -> SearchHit {
    let (source, row_id) = memorywhale_core::sqlite::decode_id(sm.memory.id);
    SearchHit {
        id: sm.memory.id,
        source: source.tag(),
        row_id,
        text: redact(&sm.memory.text),
        score: sm.percent(),
        reasons: sm.reasons(),
        signals: sm
            .signals
            .iter()
            .map(|s| Signal {
                name: s.name.clone(),
                score: s.score,
                applicable: s.applicable,
                detail: s.detail.clone(),
            })
            .collect(),
        created_at: sm.memory.created_at.to_rfc3339(),
        agent: provenance::label(sm.memory.agent.as_deref()),
    }
}

/// The embedding model whose vectors we cache (matches `OllamaEmbedder::default`).
const EMBED_MODEL: &str = "nomic-embed-text";

/// Stable-ish hash of a memory's text, used to invalidate the embedding cache
/// when the underlying text changes.
fn text_hash(s: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn cache_get(conn: &Connection, id: i64, hash: &str) -> Option<Vec<f32>> {
    conn.query_row(
        "SELECT vec FROM memory_embeddings WHERE memory_id = ?1 AND model = ?2 AND text_hash = ?3",
        params![id, EMBED_MODEL, hash],
        |r| r.get::<_, Vec<u8>>(0),
    )
    .ok()
    .map(|b| memorywhale_core::embed::bytes_to_vec(&b))
    .filter(|v| !v.is_empty())
}

fn cache_put(conn: &Connection, id: i64, hash: &str, vec: &[f32]) {
    let _ = conn.execute(
        "INSERT OR REPLACE INTO memory_embeddings (memory_id, model, text_hash, vec)
         VALUES (?1, ?2, ?3, ?4)",
        params![
            id,
            EMBED_MODEL,
            hash,
            memorywhale_core::embed::vec_to_bytes(vec)
        ],
    );
}

/// Fill each memory's embedding from the cache, computing and caching misses.
/// Fails when Ollama is not running, so the caller falls back to lexical.
fn fill_embeddings(
    conn: &Connection,
    mems: &mut [memorywhale_core::Memory],
    embedder: &dyn memorywhale_core::embed::Embedder,
) -> anyhow::Result<()> {
    for m in mems.iter_mut() {
        let hash = text_hash(&m.text);
        if let Some(v) = cache_get(conn, m.id, &hash) {
            m.embedding = Some(v);
        } else {
            let v = embedder.embed(&m.text)?;
            cache_put(conn, m.id, &hash, &v);
            m.embedding = Some(v);
        }
    }
    Ok(())
}

/// Lexical ranking always; local Ollama embeddings too when the server runs,
/// with each memory's vector cached so only the query is embedded per search.
fn build_engine(
    conn: &Connection,
    mut mems: Vec<memorywhale_core::Memory>,
) -> memorywhale_core::engine::BuiltinEngine {
    use memorywhale_core::engine::BuiltinEngine;
    let embedder = std::sync::Arc::new(memorywhale_core::embed::OllamaEmbedder::default());
    if fill_embeddings(conn, &mut mems, embedder.as_ref()).is_ok() {
        BuiltinEngine::new(mems.clone())
            .with_embedder(embedder)
            .unwrap_or_else(|_| BuiltinEngine::new(mems))
    } else {
        BuiltinEngine::new(mems)
    }
    .with_store_context(conn)
}

#[derive(Default, serde::Deserialize)]
pub struct SearchFilters {
    agent: Option<String>,
    source: Option<String>,
    from: Option<chrono::NaiveDate>,
    through: Option<chrono::NaiveDate>,
}

fn search_memories(
    conn: &Connection,
    filters: SearchFilters,
) -> Res<Vec<memorywhale_core::Memory>> {
    if matches!((filters.from, filters.through), (Some(start), Some(end)) if start > end) {
        return Err("Start date must not be later than the end date.".into());
    }
    let agent = filters.agent.map(|value| format!("agent:{value}"));
    let source = filters.source.map(|value| format!("source:{value}"));
    let terms: Vec<_> = [agent.as_deref(), source.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    let (criteria, _) = memorywhale_cli::parse_search_filters(&terms)?;
    let memories = memorywhale_core::sqlite::load_memories(conn).map_err(|e| e.to_string())?;
    let mut memories = memorywhale_cli::filter_memories(memories, &criteria);
    // Compare local calendar days, including fractional seconds and DST transitions.
    if filters.from.is_some() || filters.through.is_some() {
        memories.retain(|m| {
            let day = m.created_at.with_timezone(&chrono::Local).date_naive();
            filters.from.is_none_or(|start| day >= start)
                && filters.through.is_none_or(|end| day <= end)
        });
    }
    Ok(memories)
}

#[tauri::command]
pub fn search(
    state: tauri::State<AppState>,
    query: String,
    limit: Option<usize>,
    filters: Option<SearchFilters>,
) -> Res<Vec<SearchHit>> {
    let engine = {
        let conn = db(&state)?;
        let memories = search_memories(&conn, filters.unwrap_or_default())?;
        build_engine(&conn, memories)
    };
    let q = memorywhale_core::Query::new(query, Utc::now());
    Ok(engine
        .retrieve_matches(&q, limit.unwrap_or(20))
        .iter()
        .map(to_hit)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbox_filters_before_limit_and_keeps_retired_proposals_hidden() {
        let mut conn = Connection::open_in_memory().unwrap();
        memorywhale_cli::storage::initialize(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO bookmarks(id,label,created_at,approved,author_kind,author_name,status,expires_at)
             VALUES (1,'token=ghp_abcdefghijklmnopqrstuvwxyz0123456789','2026-12-01',0,'agent','password: hunter2secret','active',NULL),
                    (2,'stale','2026-12-01',0,'agent','rho','stale',NULL),
                    (3,'expired','2026-12-01',0,'agent','rho','active','2020-01-01');
             WITH RECURSIVE nums(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM nums WHERE n<500)
             INSERT INTO bookmarks(label,created_at) SELECT 'newer', '2026-12-02' FROM nums;"
        ).unwrap();
        let inbox = lessons_of(&conn, true).unwrap();
        assert_eq!(inbox.len(), 1);
        assert_eq!(inbox[0].id, 1);
        assert_eq!(overview_of(&conn).unwrap().pending_lessons, 1);
        let snapshot = serde_json::to_string(&inbox).unwrap();
        assert!(!snapshot.contains("hunter2secret"));
        assert!(!snapshot.contains("ghp_abcdef"));
        let rev = &inbox[0].revision;
        assert!(change_lesson(&mut conn, 1, rev, LessonAction::Correct("publish me")).is_err());
        assert!(change_lesson(&mut conn, 1, rev, LessonAction::Retire).is_err());
        change_lesson(&mut conn, 1, rev, LessonAction::Approve).unwrap();
        assert!(change_lesson(&mut conn, 1, rev, LessonAction::Delete).is_err());
        assert!(lessons_of(&conn, true).unwrap().is_empty());
    }

    #[test]
    fn correction_is_atomic_and_preserves_scope_expiry_and_evidence() {
        let mut conn = Connection::open_in_memory().unwrap();
        memorywhale_cli::storage::initialize(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO bookmarks(id,label,cwd,created_at,author_kind,author_name,expires_at)
             VALUES (1,'original','/synthetic-workspace','2026-01-01','agent','rho','2099-01-01T00:00:00Z');
             INSERT INTO retrieval_feedback(memory_id,kind,created_at) VALUES (3000000001,'helpful','2026-01-01');
             CREATE TRIGGER block_replace BEFORE UPDATE OF status ON bookmarks
             BEGIN SELECT RAISE(ABORT,'simulated write failure'); END;"
        ).unwrap();
        let rev = lessons_of(&conn, false).unwrap().remove(0).revision;
        let error = change_lesson(&mut conn, 1, &rev, LessonAction::Correct("new")).unwrap_err();
        assert!(error.contains("simulated write failure"));
        let initial = lessons_of(&conn, false).unwrap();
        assert_eq!(initial.len(), 1);
        assert_eq!(initial[0].status, "active");
        conn.execute_batch("DROP TRIGGER block_replace").unwrap();
        for text in [" ", "original", "password: hunter2secret", "key=[REDACTED]"] {
            assert!(change_lesson(&mut conn, 1, &rev, LessonAction::Correct(text)).is_err());
        }
        change_lesson(&mut conn, 1, &rev, LessonAction::Correct("new")).unwrap();
        let rows = lessons_of(&conn, false).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].status, "superseded");
        assert_eq!(rows[1].label, "original");
        assert_eq!(rows[1].proposed_by.as_deref(), Some("rho"));
        assert_eq!(rows[1].observations.as_ref().unwrap().helpful, 1);
        assert_eq!(rows[0].label, "new");
        assert_eq!(rows[0].evidence, "no evidence");
        assert!(conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM bookmarks a JOIN bookmarks b ON a.superseded_by_id=b.id
             WHERE a.id=1 AND b.author_kind='human' AND b.approved=1
             AND b.cwd=a.cwd AND b.expires_at=a.expires_at)", [], |r| r.get::<_, bool>(0)
        ).unwrap());
        assert!(change_lesson(&mut conn, 1, &rows[1].revision, LessonAction::Retire).is_err());
        change_lesson(
            &mut conn,
            rows[0].id,
            &rows[0].revision,
            LessonAction::Retire,
        )
        .unwrap();
        let retired = lessons_of(&conn, false).unwrap();
        assert_eq!(retired.len(), 2);
        assert_eq!(retired[0].status, "stale");
    }

    #[test]
    fn desktop_search_scopes_before_ranking_and_limit() {
        use chrono::{Local, TimeZone};
        let conn = Connection::open_in_memory().unwrap();
        memorywhale_cli::storage::initialize(&conn).unwrap();
        let day = chrono::NaiveDate::from_ymd_opt(2025, 2, 12).unwrap();
        let at = |h, m, s, ns| {
            Local
                .from_local_datetime(&day.and_hms_nano_opt(h, m, s, ns).unwrap())
                .single()
                .unwrap()
                .with_timezone(&Utc)
        };
        let first = at(0, 0, 0, 0);
        let last = at(23, 59, 59, 999_999_999);
        let add = |agent: Option<&str>, when: chrono::DateTime<Utc>| {
            conn.execute(
                "INSERT INTO command_runs(command, argv_json, cwd, exit_code, stderr, notes, created_at, agent)
                 VALUES('linker', '[\"linker\"]', '/w', 0, '', '', ?1, ?2)",
                params![when.to_rfc3339(), agent],
            ).unwrap();
        };
        for n in 0..25 {
            add(Some("claude"), last + chrono::Duration::days(n + 1));
        }
        add(Some("claude"), first);
        add(None, first - chrono::Duration::nanoseconds(1));
        add(None, first);
        add(None, last);
        add(None, last + chrono::Duration::nanoseconds(1));
        let q = memorywhale_core::Query::new("linker", last + chrono::Duration::days(26));
        let run = |filters| {
            memorywhale_core::engine::BuiltinEngine::new(search_memories(&conn, filters).unwrap())
                .retrieve_matches(&q, 20)
        };
        let page = run(SearchFilters::default());
        assert_eq!(page.len(), 20);
        let filters = || SearchFilters {
            agent: Some("terminal".into()),
            source: Some("command".into()),
            from: Some(day),
            through: Some(day),
        };
        let hits = run(filters());
        assert_eq!(hits.len(), 2);
        for hit in hits {
            assert!(hit.memory.agent.is_none());
            assert!([first, last].contains(&hit.memory.created_at));
            assert!(!page.iter().any(|other| other.memory.id == hit.memory.id));
        }
        assert!(run(SearchFilters {
            source: Some("note".into()),
            ..filters()
        })
        .is_empty());
        assert!(search_memories(
            &conn,
            SearchFilters {
                through: day.pred_opt(),
                ..filters()
            }
        )
        .is_err());
        assert!(search_memories(
            &conn,
            SearchFilters {
                agent: Some("invalid".into()),
                ..filters()
            }
        )
        .is_err());
    }

    #[test]
    fn runs_filter_and_detail_shows_what_ran_next() {
        let conn = Connection::open_in_memory().unwrap();
        memorywhale_cli::storage::initialize(&conn).unwrap();
        let add = |argv: &[&str], cwd: &str, exit: i64, notes: &str| {
            conn.execute(
                "INSERT INTO command_runs(command, argv_json, cwd, exit_code, stderr, notes, created_at)
                 VALUES(?1, ?2, ?3, ?4, 'error: linker `cc` not found', ?5, datetime('now'))",
                params![
                    argv[0],
                    serde_json::to_string(argv).unwrap(),
                    cwd,
                    exit,
                    notes
                ],
            )
            .unwrap();
        };
        add(
            &["cargo", "build"],
            "/w",
            101,
            "token=ghp_abcdefghijklmnopqrstuvwxyz0123456789",
        );
        add(&["xcode-select", "--install"], "/w", 0, "");
        add(&["cargo", "build"], "/w", 0, "");
        add(&["ls"], "/elsewhere", 0, "");

        assert_eq!(runs(&conn, "", false, 10).unwrap().len(), 4);
        let failures = runs(&conn, "", true, 10).unwrap();
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].command, "cargo build");
        assert!(
            !failures[0].notes.contains("ghp_abcdef"),
            "{}",
            failures[0].notes
        );
        assert_eq!(runs(&conn, "xcode", false, 10).unwrap().len(), 1);
        assert_eq!(runs(&conn, "linker", false, 10).unwrap().len(), 4);

        let d = detail(&conn, failures[0].id).unwrap();
        assert_eq!(d.stderr, "error: linker `cc` not found");
        let next: Vec<_> = d.next.iter().map(|r| r.command.as_str()).collect();
        assert_eq!(next, ["xcode-select --install", "cargo build"]);

        conn.execute(
            "INSERT INTO recall_hints(run_id, fix_argv_json, created_at, kind, text)
             VALUES(?1, '[\"xcode-select\",\"--install\"]', datetime('now'), 'note', 'token=ghp_abcdefghijklmnopqrstuvwxyz0123456789')",
            [failures[0].id],
        )
        .unwrap();
        let e = events(&conn, 10).unwrap();
        assert_eq!(e[0].stem, "cargo build");
        assert!(!e[0].event.text.as_deref().unwrap().contains("ghp_abcdef"));

        assert_eq!(tail("ab€cd", 3), "cd");
        let o = overview_of(&conn).unwrap();
        assert_eq!((o.commands, o.failures), (4, 1));
        assert_eq!(o.agents, vec![("terminal".to_string(), 4)]);
    }
}
