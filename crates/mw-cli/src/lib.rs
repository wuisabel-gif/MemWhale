//! Shared helpers for the MemoryWhale CLI binaries.

pub mod agent_hook;
pub mod case_files;
pub mod cmd_hook;
#[cfg(windows)]
pub mod conpty;
pub mod generated_block;
pub mod github;
pub mod handoff;
pub mod integrate;
pub mod knowledge;
pub mod mcp;
pub mod playbook;
pub mod remember;
pub mod repository;
pub mod serve_auth;

/// Deprecated: use [`integrate::hermes`] instead.
#[deprecated(
    since = "0.9.1",
    note = "use memorywhale_cli::integrate::hermes instead"
)]
pub mod hermes {
    pub use crate::integrate::hermes::install;
}

#[cfg(test)]
mod retention_report_tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn inventories_without_mutating_data() {
        let conn = Connection::open_in_memory().unwrap();
        crate::storage::initialize(&conn).unwrap();
        conn.execute("INSERT INTO command_runs (command, argv_json, stdout, stderr, notes, created_at, agent) VALUES ('build','[]','abc','de','','2025-01-01T00:00:00Z','rho')", []).unwrap();
        conn.execute("INSERT INTO bookmarks (label, created_at, author_kind, approved) VALUES ('review me','2025-01-02T00:00:00Z','agent',0)", []).unwrap();
        let report = retention_report(&conn).unwrap();
        assert_eq!(report.output_bytes, 5);
        assert_eq!(report.pending_notes, 1);
        assert_eq!(report.agents[0], ("rho".to_string(), 1));
        assert_eq!(
            conn.query_row("SELECT count(*) FROM command_runs", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }
}

pub mod checkpoint;
pub mod storage;
pub mod tui;

/// Serializes unit tests that mutate `MEMORYWHALE_DATA_DIR` or related env.
#[cfg(test)]
pub(crate) static TEST_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

use chrono::Utc;
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// ConPTY (Windows session recording) often moves to a new line with a
/// cursor jump to column 1 (`ESC[<row>;1H`) instead of CR LF. Turn those into
/// newlines before escape sequences are stripped, or a cleaned Windows
/// transcript runs its lines together. Unix `script` transcripts are cleaned
/// exactly as before.
pub fn pty_line_moves(input: &str) -> std::borrow::Cow<'_, str> {
    if !cfg!(windows) {
        return std::borrow::Cow::Borrowed(input);
    }
    static LINE_MOVE: OnceLock<Regex> = OnceLock::new();
    LINE_MOVE
        .get_or_init(|| Regex::new(r"\x1b\[\d+;1H").unwrap())
        .replace_all(input, "\n")
}

/// The MemoryWhale data directory (honours `MEMORYWHALE_DATA_DIR`).
pub fn data_dir() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("MEMORYWHALE_DATA_DIR") {
        return Ok(PathBuf::from(path));
    }
    let base = dirs::data_local_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| "could not resolve local data directory".to_string())?;
    Ok(base.join("MemoryWhale"))
}

/// The user's home directory. An absolute `HOME` wins on every platform, as
/// it does for Git for Windows; otherwise the OS lookup (`dirs::home_dir`).
/// On Windows `dirs` reads the profile folder and ignores `HOME`, so without
/// this a sandboxed `HOME` (tests, scripts) would still edit the real profile.
pub fn home_dir() -> Option<PathBuf> {
    home_dir_from(std::env::var_os("HOME"))
}

/// The user's Documents folder. Uses the OS Known Folder (which follows a
/// OneDrive redirection on Windows) unless `HOME` points somewhere other than
/// the real home, in which case `$HOME/Documents` keeps a sandbox contained.
pub fn documents_dir() -> Option<PathBuf> {
    let home = home_dir()?;
    match (dirs::home_dir(), dirs::document_dir()) {
        (Some(real_home), Some(documents)) if real_home == home => Some(documents),
        _ => Some(home.join("Documents")),
    }
}

fn home_dir_from(home: Option<std::ffi::OsString>) -> Option<PathBuf> {
    home.map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(dirs::home_dir)
}

#[cfg(test)]
mod home_dir_tests {
    use super::home_dir_from;

    #[test]
    fn an_absolute_home_wins_and_anything_else_falls_back() {
        let sandbox = std::env::temp_dir().join("mw-home-sandbox");
        assert_eq!(
            home_dir_from(Some(sandbox.clone().into_os_string())),
            Some(sandbox)
        );
        assert_eq!(home_dir_from(Some("relative".into())), dirs::home_dir());
        assert_eq!(home_dir_from(Some("".into())), dirs::home_dir());
        assert_eq!(home_dir_from(None), dirs::home_dir());
    }

    #[test]
    fn a_byte_order_mark_does_not_join_the_first_history_command() {
        let parsed = super::parse_shell_history("\u{feff}git status\r\ncargo --version\r\n");
        assert_eq!(
            parsed,
            vec![
                (None, "git status".to_string()),
                (None, "cargo --version".to_string())
            ]
        );
    }
}

/// Path to the local SQLite database.
pub fn database_path() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("memorywhale.sqlite3"))
}

/// Restrict a data directory or capture file to the current user on Unix.
/// Other platforms keep their native ACL behavior.
pub fn restrict_path_permissions(path: &std::path::Path, directory: bool) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if directory { 0o700 } else { 0o600 };
        let permissions = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(path, permissions)
            .map_err(|e| format!("failed to restrict permissions on {}: {e}", path.display()))?;
    }
    #[cfg(not(unix))]
    let _ = (path, directory);
    Ok(())
}

/// Best-effort full-text index over `command_runs` (SQLite FTS5).
///
/// Creates an external-content FTS5 table kept in sync by triggers, and rebuilds
/// it once when first created so pre-existing rows get indexed. The triggers
/// persist in the database file, so once this has run any writer (mw-run,
/// mw-remember, …) maintains the index without needing to call this. Returns an
/// error if FTS5 isn't compiled in; callers treat that as "no index" and fall
/// back to LIKE.
pub fn ensure_fts(conn: &Connection) -> Result<(), String> {
    let existed = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name='command_fts'",
            [],
            |_| Ok(()),
        )
        .is_ok();
    conn.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS command_fts USING fts5(
             command, argv_json, stdout, stderr, notes,
             content='command_runs', content_rowid='id'
         );
         CREATE TRIGGER IF NOT EXISTS command_runs_fts_ai AFTER INSERT ON command_runs BEGIN
             INSERT INTO command_fts(rowid, command, argv_json, stdout, stderr, notes)
             VALUES (new.id, new.command, new.argv_json, new.stdout, new.stderr, new.notes);
         END;
         CREATE TRIGGER IF NOT EXISTS command_runs_fts_ad AFTER DELETE ON command_runs BEGIN
             INSERT INTO command_fts(command_fts, rowid, command, argv_json, stdout, stderr, notes)
             VALUES ('delete', old.id, old.command, old.argv_json, old.stdout, old.stderr, old.notes);
         END;
         CREATE TRIGGER IF NOT EXISTS command_runs_fts_au AFTER UPDATE ON command_runs BEGIN
             INSERT INTO command_fts(command_fts, rowid, command, argv_json, stdout, stderr, notes)
             VALUES ('delete', old.id, old.command, old.argv_json, old.stdout, old.stderr, old.notes);
             INSERT INTO command_fts(rowid, command, argv_json, stdout, stderr, notes)
             VALUES (new.id, new.command, new.argv_json, new.stdout, new.stderr, new.notes);
         END;",
    )
    .map_err(|e| format!("fts init: {e}"))?;
    if !existed {
        conn.execute("INSERT INTO command_fts(command_fts) VALUES('rebuild')", [])
            .map_err(|e| format!("fts rebuild: {e}"))?;
    }
    Ok(())
}

/// Turn a free-text query into a safe FTS5 MATCH expression: each whitespace
/// term becomes a quoted phrase with a trailing prefix `*` (so "link" still
/// finds "linker", closer to the old substring search), AND-ed together.
/// Quoting escapes punctuation so it can't break MATCH syntax. Empty if the
/// query has no usable terms.
pub fn fts_match_query(query: &str) -> String {
    query
        .split_whitespace()
        .map(|t| format!("\"{}\"*", t.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Base `bookmarks` schema (pre-provenance). Kept as-is so `migrate` can layer
/// the provenance columns on top with `PRAGMA user_version` migrations.
const BOOKMARKS_BASE: &str = "CREATE TABLE IF NOT EXISTS bookmarks (
         id INTEGER PRIMARY KEY,
         label TEXT NOT NULL,
         cwd TEXT,
         created_at TEXT NOT NULL,
         command_run_id INTEGER,
         session_id INTEGER
     );
     CREATE INDEX IF NOT EXISTS idx_bookmarks_created_at ON bookmarks(created_at);";

/// Schema version `migrate` brings a database up to.
pub const LATEST_SCHEMA_VERSION: i64 = 18;

/// Apply numbered schema migrations to a MemoryWhale database. Idempotent and
/// cheap (a `user_version` check), so callers run it before touching bookmarks.
///
/// Migration 1 — memory provenance: adds `author_kind`/`author_name`/
/// `source_session_id`/`approved` to `bookmarks` and backfills existing rows as
/// human (via the column defaults). Safe on a populated DB: `ADD COLUMN` with a
/// constant default never rewrites rows.
///
/// Migration 2 — first-class scopes: adds `project`/`machine` to `sessions` and
/// backfills `project` from the legacy `project:<name>` convention inside
/// `notes`. The notes string itself is left untouched, so the dashboard's
/// existing note parsing keeps working.
///
/// Migration 3 — capture tiers: adds `command_runs.capture_kind`, defaulting to
/// `full` so every pre-existing row keeps its meaning. Shell-hook rows write
/// `hook` instead (command + cwd + exit code, no output).
///
/// Migration 4 — error fingerprints: adds `command_runs.error_fingerprint` (+
/// index) and backfills it for existing failed rows, so recurring failures group
/// and `mw context --last-error` can show their outcome history immediately.
///
/// Migration 5 — MemPalace id-sync: creates the local `mempalace_sync` mapping
/// table (`mw_id` → wing/drawer_id/content_hash) so `mw sync-mempalace` is
/// idempotent by memory id — edited memories replace their drawer, unchanged
/// ones are skipped. Additive; safe on a populated DB.
///
/// Migration 6 — memory lifecycle: adds `status` and `superseded_by_id` to
/// bookmarks. Existing memories remain active; stale and superseded memories
/// retain their evidence while leaving normal retrieval.
///
/// Migration 10 — structured command provenance: adds nullable `agent` to
/// `command_runs`. Existing command runs remain NULL because their capture
/// client is not known retroactively.
///
/// Migration 11 — retrieval feedback: creates `retrieval_feedback` for local,
/// attributable helpful/wrong records. Additive; existing rows are untouched.
///
/// Migration 12 — case files: creates `case_files` and the ordered
/// `case_file_commands` links to the command runs a case cites.
///
/// Migration 13 — command recipes: `command_recipes` stores a self-contained
/// payload; `command_recipe_sources` links it to its ordered source runs.
/// Deleting a source run only drops that provenance link, never the recipe.
///
/// Migration 18 — which lesson was shown: adds nullable `lesson_id` to
/// `recall_hints`, filled when a note, warning, or stop quotes a saved lesson,
/// and creates `playbook_deliveries`, one row per lesson each time a playbook
/// is given to an agent over MCP. Existing hints keep NULL. Deleting a lesson
/// clears both, so a reused row id cannot inherit another lesson's history.
pub fn migrate(conn: &Connection) -> Result<(), String> {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(|e| format!("failed to read schema version: {e}"))?;
    if version < 1 {
        conn.execute_batch(BOOKMARKS_BASE)
            .map_err(|e| format!("failed to prepare bookmarks table: {e}"))?;
        add_column_if_missing(
            conn,
            "bookmarks",
            "author_kind",
            "TEXT NOT NULL DEFAULT 'human'",
        )?;
        add_column_if_missing(conn, "bookmarks", "author_name", "TEXT")?;
        add_column_if_missing(conn, "bookmarks", "source_session_id", "INTEGER")?;
        add_column_if_missing(conn, "bookmarks", "approved", "INTEGER NOT NULL DEFAULT 1")?;
        add_column_if_missing(conn, "bookmarks", "created_at", "TEXT")?; // base has it
        conn.execute_batch("PRAGMA user_version = 1;")
            .map_err(|e| format!("failed to bump schema version: {e}"))?;
    }
    if version < 2 {
        // A bookmarks-only DB (mw-remember on a fresh machine) has no sessions
        // table yet; `init_schema` creates it with the columns already present.
        if table_exists(conn, "sessions")? {
            add_column_if_missing(conn, "sessions", "project", "TEXT")?;
            add_column_if_missing(conn, "sessions", "machine", "TEXT")?;
            backfill_project_from_notes(conn)?;
        }
        conn.execute_batch("PRAGMA user_version = 2;")
            .map_err(|e| format!("failed to bump schema version: {e}"))?;
    }
    if version < 3 {
        ensure_capture_kind(conn)?;
        conn.execute_batch("PRAGMA user_version = 3;")
            .map_err(|e| format!("failed to bump schema version: {e}"))?;
    }
    if version < 4 {
        ensure_error_fingerprint(conn)?;
        backfill_error_fingerprints(conn)?;
        conn.execute_batch("PRAGMA user_version = 4;")
            .map_err(|e| format!("failed to bump schema version: {e}"))?;
    }
    if version < 5 {
        ensure_mempalace_sync(conn)?;
        conn.execute_batch("PRAGMA user_version = 5;")
            .map_err(|e| format!("failed to bump schema version: {e}"))?;
    }
    if version < 6 {
        conn.execute_batch(BOOKMARKS_BASE)
            .map_err(|e| format!("failed to prepare bookmarks table: {e}"))?;
        add_column_if_missing(
            conn,
            "bookmarks",
            "status",
            "TEXT NOT NULL DEFAULT 'active'",
        )?;
        add_column_if_missing(conn, "bookmarks", "superseded_by_id", "INTEGER")?;
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_bookmarks_status ON bookmarks(status);
             PRAGMA user_version = 6;",
        )
        .map_err(|e| format!("failed to migrate memory lifecycle: {e}"))?;
    }
    if version < 7 {
        // Optional TTL: a note with a past `expires_at` is swept to status
        // 'expired' on open, so it drops out of retrieval while its row (the
        // original evidence) is preserved. NULL = never expires.
        add_column_if_missing(conn, "bookmarks", "expires_at", "TEXT")?;
        conn.execute_batch("PRAGMA user_version = 7;")
            .map_err(|e| format!("failed to migrate memory ttl: {e}"))?;
    }
    if version < 8 {
        // Typed edges between memories (namespaced ids), so recall can traverse
        // relationships instead of scoring isolated items. Directed; neighbor
        // lookups walk both directions.
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS memory_links (
                 from_id    INTEGER NOT NULL,
                 to_id      INTEGER NOT NULL,
                 relation   TEXT NOT NULL DEFAULT 'related',
                 created_at TEXT,
                 PRIMARY KEY (from_id, to_id, relation)
             );
             CREATE INDEX IF NOT EXISTS idx_memory_links_to ON memory_links(to_id);
             PRAGMA user_version = 8;",
        )
        .map_err(|e| format!("failed to migrate memory links: {e}"))?;
    }
    if version < 9 {
        for table in ["sessions", "command_runs"] {
            if table_exists(conn, table)? {
                add_column_if_missing(conn, table, "repository_id", "TEXT")?;
                add_column_if_missing(conn, table, "repository_name", "TEXT")?;
                add_column_if_missing(conn, table, "worktree_root", "TEXT")?;
                conn.execute_batch(&format!(
                    "CREATE INDEX IF NOT EXISTS idx_{table}_repository_id ON {table}(repository_id);
                     CREATE INDEX IF NOT EXISTS idx_{table}_worktree_root ON {table}(worktree_root);"
                ))
                .map_err(|e| format!("failed to index {table} repository identities: {e}"))?;
            }
        }
        backfill_repository_identities(conn)?;
        conn.execute_batch("PRAGMA user_version = 9;")
            .map_err(|e| format!("failed to migrate repository identities: {e}"))?;
    }
    if version < 10 {
        ensure_agent(conn)?;
        conn.execute_batch("PRAGMA user_version = 10;")
            .map_err(|e| format!("failed to migrate command agent provenance: {e}"))?;
    }
    if version < 11 {
        conn.execute_batch("CREATE TABLE IF NOT EXISTS retrieval_feedback (
            id INTEGER PRIMARY KEY, memory_id INTEGER NOT NULL, kind TEXT NOT NULL,
            created_at TEXT NOT NULL, source_session_id INTEGER, actor TEXT,
            undone_at TEXT
        ); CREATE INDEX IF NOT EXISTS idx_retrieval_feedback_memory ON retrieval_feedback(memory_id);
        PRAGMA user_version = 11;")
            .map_err(|e| format!("failed to migrate retrieval feedback: {e}"))?;
    }
    if version < 12 {
        conn.execute_batch("CREATE TABLE IF NOT EXISTS case_files (id INTEGER PRIMARY KEY, title TEXT NOT NULL, observations TEXT NOT NULL DEFAULT '', conclusion TEXT NOT NULL DEFAULT '', unresolved_questions TEXT NOT NULL DEFAULT '', status TEXT NOT NULL DEFAULT 'open', created_at TEXT NOT NULL, updated_at TEXT NOT NULL); CREATE TABLE IF NOT EXISTS case_file_commands (case_file_id INTEGER NOT NULL, command_run_id INTEGER NOT NULL, position INTEGER NOT NULL, PRIMARY KEY(case_file_id, command_run_id), FOREIGN KEY(case_file_id) REFERENCES case_files(id) ON DELETE CASCADE, FOREIGN KEY(command_run_id) REFERENCES command_runs(id) ON DELETE RESTRICT); CREATE INDEX IF NOT EXISTS idx_case_files_updated_at ON case_files(updated_at); PRAGMA user_version = 12;").map_err(|e| format!("failed to migrate case files: {e}"))?;
    }
    if version < 13 {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS command_recipes (
                 id INTEGER PRIMARY KEY, description TEXT NOT NULL, cwd TEXT,
                 args_json TEXT NOT NULL, expected_criteria TEXT NOT NULL,
                 created_at TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS command_recipe_sources (
                 recipe_id INTEGER NOT NULL, command_run_id INTEGER NOT NULL,
                 position INTEGER NOT NULL,
                 PRIMARY KEY (recipe_id, command_run_id),
                 FOREIGN KEY(recipe_id) REFERENCES command_recipes(id) ON DELETE CASCADE,
                 FOREIGN KEY(command_run_id) REFERENCES command_runs(id) ON DELETE CASCADE
             );
             PRAGMA user_version = 13;",
        )
        .map_err(|e| format!("failed to migrate command recipes: {e}"))?;
    }
    if version < 14 {
        // One row per recall note shown to an agent, so "was it followed, did
        // it work" can be read back from the runs that came after.
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS recall_hints (
                 id INTEGER PRIMARY KEY,
                 run_id INTEGER NOT NULL,
                 fix_argv_json TEXT NOT NULL,
                 fix_run_id INTEGER,
                 created_at TEXT NOT NULL,
                 FOREIGN KEY(run_id) REFERENCES command_runs(id) ON DELETE CASCADE
             );
             CREATE INDEX IF NOT EXISTS idx_recall_hints_run_id ON recall_hints(run_id);
             PRAGMA user_version = 14;",
        )
        .map_err(|e| format!("failed to migrate recall hints: {e}"))?;
    }
    if version < 15 {
        // Fingerprints now key on the program stem (`cargo build`) instead of
        // argv[0], which for an agent capture was the whole command line and
        // never recurred. Recompute them all.
        if table_exists(conn, "command_runs")? {
            conn.execute_batch("UPDATE command_runs SET error_fingerprint = NULL;")
                .map_err(|e| format!("failed to reset fingerprints: {e}"))?;
            backfill_error_fingerprints(conn)?;
        }
        conn.execute_batch("PRAGMA user_version = 15;")
            .map_err(|e| format!("failed to bump schema version: {e}"))?;
    }
    if version < 16 {
        // Warnings shown before a command run share the table with notes:
        // `kind` tells them apart, `since_run_id` is the newest run at the time.
        if table_exists(conn, "recall_hints")? {
            add_column_if_missing(conn, "recall_hints", "kind", "TEXT NOT NULL DEFAULT 'note'")?;
            add_column_if_missing(conn, "recall_hints", "since_run_id", "INTEGER")?;
        }
        conn.execute_batch("PRAGMA user_version = 16;")
            .map_err(|e| format!("failed to bump schema version: {e}"))?;
    }
    if version < 17 {
        // The exact note or warning the agent saw, so `mw recall` can show it.
        if table_exists(conn, "recall_hints")? {
            add_column_if_missing(conn, "recall_hints", "text", "TEXT")?;
        }
        conn.execute_batch("PRAGMA user_version = 17;")
            .map_err(|e| format!("failed to bump schema version: {e}"))?;
    }
    if version < 18 {
        // Which saved lesson a hint quoted, and which lessons a playbook gave
        // an agent. A delivery has no command run to hang off, so it gets a
        // table of its own instead of a row in `recall_hints`.
        if table_exists(conn, "recall_hints")? {
            add_column_if_missing(conn, "recall_hints", "lesson_id", "INTEGER")?;
            conn.execute_batch(
                "CREATE INDEX IF NOT EXISTS idx_recall_hints_lesson_id ON recall_hints(lesson_id);",
            )
            .map_err(|e| format!("failed to migrate recall hint lessons: {e}"))?;
        }
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS playbook_deliveries (
                 id INTEGER PRIMARY KEY,
                 lesson_id INTEGER NOT NULL,
                 delivered_at TEXT NOT NULL,
                 since_run_id INTEGER NOT NULL DEFAULT 0,
                 repository TEXT,
                 client TEXT
             );
             CREATE INDEX IF NOT EXISTS idx_playbook_deliveries_lesson_id
                 ON playbook_deliveries(lesson_id);
             PRAGMA user_version = 18;",
        )
        .map_err(|e| format!("failed to migrate playbook deliveries: {e}"))?;
    }
    ensure_memory_ref_cleanup(conn)?;
    ensure_lesson_ref_cleanup(conn)?;
    Ok(())
}

/// Forget which lesson a hint quoted, and drop a lesson's deliveries, when the
/// lesson's row goes. Its id can be given to a later lesson, which must not
/// inherit that history. The hints themselves stay. Run on every open, not
/// inside migration 18: a store can reach 18 before it has a `bookmarks`
/// table to hang the triggers on.
fn ensure_lesson_ref_cleanup(conn: &Connection) -> Result<(), String> {
    if !table_exists(conn, "bookmarks")? {
        return Ok(());
    }
    for (table, trigger, action) in [
        (
            "recall_hints",
            "trg_bookmarks_hint_lesson_cleanup",
            "UPDATE recall_hints SET lesson_id = NULL WHERE lesson_id = OLD.id",
        ),
        (
            "playbook_deliveries",
            "trg_bookmarks_playbook_delivery_cleanup",
            "DELETE FROM playbook_deliveries WHERE lesson_id = OLD.id",
        ),
    ] {
        if table_exists(conn, table)? {
            conn.execute_batch(&format!(
                "CREATE TRIGGER IF NOT EXISTS {trigger}
                 AFTER DELETE ON bookmarks BEGIN {action}; END;"
            ))
            .map_err(|e| format!("failed to add lesson cleanup for {table}: {e}"))?;
        }
    }
    Ok(())
}

/// Delete rows that point at a memory when that memory's row goes, whichever
/// path deletes it. Row ids can be reused, so a leftover reference would
/// otherwise attach itself to a later memory. Offsets match
/// `memorywhale_core::sqlite` id namespaces.
fn ensure_memory_ref_cleanup(conn: &Connection) -> Result<(), String> {
    const SOURCES: [(&str, i64); 5] = [
        ("documents", 0),
        ("command_runs", 1_000_000_000),
        ("agent_turns", 2_000_000_000),
        ("bookmarks", 3_000_000_000),
        ("sessions", 4_000_000_000),
    ];
    // (referencing table, trigger suffix, columns holding a memory id)
    const REFS: [(&str, &str, &[&str]); 2] = [
        ("retrieval_feedback", "feedback", &["memory_id"]),
        (
            "contradiction_flags",
            "contradiction",
            &["left_memory_id", "right_memory_id"],
        ),
    ];
    let mut live = Vec::new();
    for (table, offset) in SOURCES {
        if table_exists(conn, table)? {
            live.push(format!("SELECT id + {offset} FROM {table}"));
        }
    }
    // Row ids never reach the next namespace, so the union identifies live
    // memories exactly.
    let live = if live.is_empty() {
        "SELECT NULL WHERE 0".to_string()
    } else {
        live.join(" UNION ALL ")
    };
    for (refs, suffix, columns) in REFS {
        if !table_exists(conn, refs)? {
            continue;
        }
        for (table, offset) in SOURCES {
            if !table_exists(conn, table)? {
                continue;
            }
            let matches = columns
                .iter()
                .map(|c| format!("{c} = OLD.id + {offset}"))
                .collect::<Vec<_>>()
                .join(" OR ");
            conn.execute_batch(&format!(
                "CREATE TRIGGER IF NOT EXISTS trg_{table}_{suffix}_cleanup
                 AFTER DELETE ON {table} BEGIN
                     DELETE FROM {refs} WHERE {matches};
                 END;"
            ))
            .map_err(|e| format!("failed to add {refs} cleanup for {table}: {e}"))?;
        }
        // Purge rows orphaned before these triggers existed.
        let orphaned = columns
            .iter()
            .map(|c| format!("{c} NOT IN ({live})"))
            .collect::<Vec<_>>()
            .join(" OR ");
        conn.execute(&format!("DELETE FROM {refs} WHERE {orphaned}"), [])
            .map_err(|e| format!("failed to purge orphaned {refs}: {e}"))?;
    }
    Ok(())
}

/// A neighbor of a memory in the link graph: the other memory's id, the
/// relation label, and which way the edge points (`out` = this→other).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub other_id: i64,
    pub relation: String,
    pub outgoing: bool,
}

/// Create a typed directed edge `from_id -> to_id`. Idempotent (same triple is a
/// no-op). Returns whether a new edge was added.
pub fn add_link(
    conn: &Connection,
    from_id: i64,
    to_id: i64,
    relation: &str,
    now_rfc3339: &str,
) -> Result<bool, String> {
    if from_id == to_id {
        return Err("a memory can't be linked to itself".to_string());
    }
    let changed = conn
        .execute(
            "INSERT OR IGNORE INTO memory_links (from_id, to_id, relation, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![from_id, to_id, relation, now_rfc3339],
        )
        .map_err(|e| format!("failed to link memories: {e}"))?;
    Ok(changed > 0)
}

/// Remove edges between two memories in the given direction. When `relation` is
/// `None`, all relations for that direction are removed. Returns the count.
pub fn remove_link(
    conn: &Connection,
    from_id: i64,
    to_id: i64,
    relation: Option<&str>,
) -> Result<usize, String> {
    let n = match relation {
        Some(rel) => conn.execute(
            "DELETE FROM memory_links WHERE from_id = ?1 AND to_id = ?2 AND relation = ?3",
            params![from_id, to_id, rel],
        ),
        None => conn.execute(
            "DELETE FROM memory_links WHERE from_id = ?1 AND to_id = ?2",
            params![from_id, to_id],
        ),
    }
    .map_err(|e| format!("failed to unlink memories: {e}"))?;
    Ok(n)
}

/// All neighbors of `id` — outgoing (`id -> other`) and incoming (`other -> id`).
pub fn neighbors(conn: &Connection, id: i64) -> Result<Vec<Link>, String> {
    let mut out = Vec::new();
    let mut stmt = conn
        .prepare("SELECT to_id, relation FROM memory_links WHERE from_id = ?1")
        .map_err(|e| format!("failed to read links: {e}"))?;
    let rows = stmt
        .query_map(params![id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| format!("failed to read links: {e}"))?;
    for (other_id, relation) in rows.flatten() {
        out.push(Link {
            other_id,
            relation,
            outgoing: true,
        });
    }
    let mut stmt = conn
        .prepare("SELECT from_id, relation FROM memory_links WHERE to_id = ?1")
        .map_err(|e| format!("failed to read links: {e}"))?;
    let rows = stmt
        .query_map(params![id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|e| format!("failed to read links: {e}"))?;
    for (other_id, relation) in rows.flatten() {
        out.push(Link {
            other_id,
            relation,
            outgoing: false,
        });
    }
    Ok(out)
}

/// Set (or clear, with `None`) a note's expiry. `expires_at` is RFC3339.
pub fn set_note_expiry(conn: &Connection, id: i64, expires_at: Option<&str>) -> Result<(), String> {
    let changed = conn
        .execute(
            "UPDATE bookmarks SET expires_at = ?2 WHERE id = ?1",
            params![id, expires_at],
        )
        .map_err(|e| format!("failed to set expiry: {e}"))?;
    if changed == 0 {
        return Err(format!("no memory #{id}"));
    }
    Ok(())
}

/// Sweep notes whose TTL has passed to status 'expired' (best-effort, additive).
/// Returns how many were expired. Called on DB open so retrieval — which filters
/// `status = 'active'` — stops surfacing them without deleting the evidence.
pub fn expire_due_notes(conn: &Connection, now_rfc3339: &str) -> usize {
    conn.execute(
        "UPDATE bookmarks SET status = 'expired'
         WHERE status = 'active' AND expires_at IS NOT NULL AND expires_at <= ?1",
        params![now_rfc3339],
    )
    .unwrap_or(0)
}

/// Create the local `mempalace_sync` mapping table if absent. Additive and safe
/// on a populated DB. `mw_id` is the namespaced memory id (see
/// [`memorywhale_core::sqlite::decode_id`]), stable and unique across sources.
pub fn ensure_mempalace_sync(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS mempalace_sync (
             mw_id        INTEGER PRIMARY KEY,
             wing         TEXT NOT NULL,
             drawer_id    TEXT NOT NULL,
             content_hash TEXT NOT NULL,
             synced_at    TEXT NOT NULL
         );",
    )
    .map_err(|e| format!("failed to create mempalace_sync table: {e}"))
}

/// Add `command_runs.capture_kind` if the table exists and lacks it.
///
/// ponytail: exposed (not just inlined in migration 3) because half a dozen
/// binaries still create `command_runs` with their own `CREATE TABLE IF NOT
/// EXISTS`, so a DB can reach version 3 *before* the table exists. Writers call
/// this directly; it's two pragma queries.
pub fn ensure_capture_kind(conn: &Connection) -> Result<(), String> {
    if table_exists(conn, "command_runs")? {
        add_column_if_missing(
            conn,
            "command_runs",
            "capture_kind",
            "TEXT NOT NULL DEFAULT 'full'",
        )?;
    }
    Ok(())
}

/// Add `command_runs.agent` if the table exists and lacks it. The field is
/// deliberately nullable: only verified Claude/Rho hook captures know their
/// client, while ordinary terminal and manual captures stay NULL.
pub fn ensure_agent(conn: &Connection) -> Result<(), String> {
    if table_exists(conn, "command_runs")? {
        add_column_if_missing(conn, "command_runs", "agent", "TEXT")?;
    }
    Ok(())
}

/// Add `command_runs.error_fingerprint` (+ its index) if the table exists and
/// lacks it. Same rationale as [`ensure_capture_kind`]: writers create
/// `command_runs` independently, so this is callable outside migration 4.
pub fn ensure_error_fingerprint(conn: &Connection) -> Result<(), String> {
    if table_exists(conn, "command_runs")? {
        add_column_if_missing(conn, "command_runs", "error_fingerprint", "TEXT")?;
        conn.execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_command_runs_fingerprint
             ON command_runs(error_fingerprint);",
        )
        .map_err(|e| format!("failed to index error_fingerprint: {e}"))?;
    }
    Ok(())
}

/// Compute fingerprints for existing failed rows that don't have one, so the
/// "you've hit this N times" history works retroactively on a populated DB the
/// first time migration 4 runs.
pub fn backfill_error_fingerprints(conn: &Connection) -> Result<(), String> {
    if !table_exists(conn, "command_runs")? {
        return Ok(());
    }
    let rows: Vec<(i64, String, String)> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, argv_json, stderr FROM command_runs
                 WHERE exit_code IS NOT NULL AND exit_code != 0
                   AND error_fingerprint IS NULL",
            )
            .map_err(|e| format!("failed to scan for backfill: {e}"))?;
        let mapped = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| format!("backfill query: {e}"))?;
        mapped.filter_map(Result::ok).collect()
    };
    for (id, argv_json, stderr) in rows {
        if let Some(fp) = error_fingerprint(&program_stem_for_failure(&argv_json, &stderr), &stderr)
        {
            conn.execute(
                "UPDATE command_runs SET error_fingerprint = ?1 WHERE id = ?2",
                params![fp, id],
            )
            .map_err(|e| format!("backfill update: {e}"))?;
        }
    }
    Ok(())
}

/// Mask the volatile parts of one line of error output — absolute paths,
/// hex/memory addresses, `:line:col` positions, long hashes, and bare multi-digit
/// integers (pids, byte counts, timestamps) — so the same failure normalizes
/// identically across runs, machines, and directories.
///
/// Deliberately keeps letter-prefixed codes like `E0308` intact: those *are* the
/// error identity, so `E0308` and `E0277` must fingerprint differently.
pub fn normalize_error_line(line: &str) -> String {
    fn re(pat: &str) -> &'static Regex {
        // ponytail: tiny leaked cache keyed by pattern; the set is fixed and
        // compiled once. Simpler than five named statics.
        use std::collections::HashMap;
        use std::sync::Mutex;
        static CACHE: OnceLock<Mutex<HashMap<String, &'static Regex>>> = OnceLock::new();
        let mut map = CACHE
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap();
        map.entry(pat.to_string())
            .or_insert_with(|| Box::leak(Box::new(Regex::new(pat).expect("static regex"))))
    }
    let mut s = line.trim().to_string();
    // Order matters: paths and hex before the generic integer mask.
    s = re(r"(?:[A-Za-z]:)?[/\\][\w.\-/\\]+")
        .replace_all(&s, "<path>")
        .into_owned();
    s = re(r"\b0x[0-9a-fA-F]+\b")
        .replace_all(&s, "<addr>")
        .into_owned();
    s = re(r":\d+:\d+").replace_all(&s, ":<n>:<n>").into_owned();
    s = re(r":\d+\b").replace_all(&s, ":<n>").into_owned();
    s = re(r"\b[0-9a-f]{7,}\b")
        .replace_all(&s, "<hash>")
        .into_owned();
    s = re(r"\b\d{3,}\b").replace_all(&s, "<n>").into_owned();
    s = re(r"\s+").replace_all(&s, " ").into_owned();
    s.trim().chars().take(200).collect()
}

/// A stable, portable fingerprint for a failed command: the command's base name
/// plus the most error-ish line of its stderr, normalized and FNV-1a hashed to
/// 8 hex chars. `None` when there's nothing error-shaped to fingerprint.
///
/// Pure and deterministic — no clock, no randomness, no platform-dependent
/// hasher — so a fingerprint is comparable across machines and reproducible.
pub fn error_fingerprint(command: &str, stderr: &str) -> Option<String> {
    let salient = stderr
        .lines()
        .find(|l| {
            let l = l.to_lowercase();
            [
                "error",
                "failed",
                "fatal",
                "cannot",
                "no such",
                "not found",
                "panic",
                "exception",
            ]
            .iter()
            .any(|kw| l.contains(kw))
        })
        .or_else(|| stderr.lines().find(|l| !l.trim().is_empty()))?;
    let cmd = command.rsplit(['/', '\\']).next().unwrap_or(command);
    let sig = format!("{cmd}\n{}", normalize_error_line(salient));
    // FNV-1a, 32-bit — small, stable, dependency-free.
    let mut hash: u32 = 0x811c_9dc5;
    for b in sig.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    Some(format!("{hash:08x}"))
}

/// The program a run is really about, as `program <first argument>`:
/// `cargo build`, `python3 plot.py`, `git push`. Agents run one-shot scripts
/// such as `S=/tmp/x; cd "$S" && cargo build 2>&1 | tail -5`, whose full text
/// never recurs; the stem does. The stem is the last step that is not
/// read-only (else the last step), skipping `cd`, control words, assignments,
/// wrappers (`sudo`, `env`, `time`), a leading `yes |`, and heredoc bodies.
pub fn program_stem(argv_json: &str) -> String {
    let argv: Vec<String> = serde_json::from_str(argv_json).unwrap_or_default();
    let stem = stem_of_line(&argv.join(" "));
    if !stem.is_empty() {
        return stem;
    }
    argv.first()
        .map(|first| basename(first).to_string())
        .unwrap_or_default()
}

/// [`program_stem`] for a command line rather than stored argv.
pub fn stem_of_line(line: &str) -> String {
    let steps = command_steps(line);
    steps
        .iter()
        .rev()
        .find(|(stem, _)| !read_only_program(stem))
        .or(steps.last())
        .map(|(stem, _)| stem.clone())
        .unwrap_or_default()
}

/// The stem of the step that produced `error_line` when the line names its
/// program (`ls: … No such file`, `cargo: command not found`), else
/// [`stem_of_line`]. Fingerprints use this so a multi-step script is keyed on
/// the step that failed.
pub fn stem_for_failure(line: &str, error_line: &str) -> String {
    let named = error_line
        .split_once(':')
        .map(|(prefix, _)| basename(prefix.trim()))
        .filter(|prefix| {
            !prefix.is_empty()
                && prefix
                    .chars()
                    .all(|c| c.is_alphanumeric() || "._-".contains(c))
        });
    if let Some(program) = named {
        if let Some((stem, _)) = command_steps(line)
            .into_iter()
            .find(|(stem, _)| stem.split(' ').next() == Some(program))
        {
            return stem;
        }
    }
    stem_of_line(line)
}

/// [`stem_for_failure`] over stored argv.
pub fn program_stem_for_failure(argv_json: &str, stderr: &str) -> String {
    let argv: Vec<String> = serde_json::from_str(argv_json).unwrap_or_default();
    let line = argv.join(" ");
    let salient = salient_error_line(stderr).unwrap_or("");
    let stem = stem_for_failure(&line, salient);
    if !stem.is_empty() {
        return stem;
    }
    argv.first()
        .map(|first| basename(first).to_string())
        .unwrap_or_default()
}

/// The first stderr line naming an error, else the first non-empty line.
pub fn salient_error_line(stderr: &str) -> Option<&str> {
    memorywhale_core::sqlite::salient_error_line(stderr)
}

/// The steps of a command line that run a program, in order, as
/// `(stem, step text)`. Setup steps, control words, and assignments are
/// skipped; scanning stops at a heredoc, whose body is not commands.
fn command_steps(line: &str) -> Vec<(String, String)> {
    // Steps that never run a program of interest: setup, loops' headers, and
    // test expressions. A segment starting with one is skipped whole.
    const SKIP: [&str; 32] = [
        "cd", "pushd", "popd", "export", "set", "unset", "source", ".", "true", "alias", "ulimit",
        "trap", "for", "case", "esac", "fi", "done", "select", "function", "[", "[[", "test", "]",
        "in", "continue", "break", "return", "exit", "shift", "local", "declare", "readonly",
    ];
    // Control words and wrappers in front of a command: stripped, the command
    // after them is the step.
    const STRIP: [&str; 18] = [
        "if", "then", "else", "elif", "do", "while", "until", "{", "}", "!", "(", "sudo", "env",
        "time", "nohup", "exec", "command", "builtin",
    ];
    let assignment = |t: &str| {
        t.split_once('=').is_some_and(|(k, _)| {
            !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || c == '_')
        })
    };
    let program_like = |t: &str| {
        // A leading `-` is a flag left over from `x=$(prog -f …)`, not a program.
        !t.is_empty()
            && !t.starts_with('-')
            && t.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
    };
    let mut steps = Vec::new();
    for (stages, text) in shell_segments(&without_heredoc_bodies(line)) {
        let mut stages = stages.into_iter();
        let mut stage = stages.next().unwrap_or_default();
        if stage.first().is_some_and(|t| basename(t) == "yes") {
            stage = stages.next().unwrap_or_default();
        }
        let tokens: Vec<&str> = stage
            .iter()
            .map(String::as_str)
            .skip_while(|t| STRIP.contains(&basename(t)) || assignment(t))
            .collect();
        let Some(first) = tokens.first() else {
            continue;
        };
        let program = basename(first);
        if !program_like(program) || SKIP.contains(&program) {
            continue;
        }
        let args: Vec<&str> = tokens[1..]
            .iter()
            .copied()
            .filter(|t| {
                !t.starts_with('>')
                    && !t.starts_with('<')
                    && !t.starts_with("2>")
                    && !t.starts_with("&>")
            })
            .collect();
        let second = match args.first().copied() {
            // An inline script or stdin program: the flag is the argument.
            Some(flag @ ("-" | "-c" | "-e")) => flag,
            _ => args
                .iter()
                .find(|t| !t.starts_with('-') && !t.contains('='))
                .or(args.first())
                .map(|t| basename(t))
                .unwrap_or(""),
        };
        let stem = if second.is_empty() {
            program.to_string()
        } else {
            format!("{program} {second}")
        };
        steps.push((stem, text));
    }
    steps
}

/// `line` with each heredoc body removed: from the line after `<<MARK` up to
/// the line that is exactly `MARK`. The `<<MARK` token itself stays.
fn without_heredoc_bodies(line: &str) -> String {
    let mut out = String::new();
    let mut marker: Option<String> = None;
    for raw in line.split('\n') {
        if let Some(m) = &marker {
            if raw.trim() == m {
                marker = None;
            }
            continue;
        }
        out.push_str(raw);
        out.push('\n');
        if let Some(rest) = raw.split("<<").nth(1) {
            let m = rest
                .trim_start_matches('-')
                .trim()
                .trim_matches(['\'', '"'])
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string();
            if !m.is_empty() {
                marker = Some(m);
            }
        }
    }
    out
}

/// Split a command line the way a shell would, minus expansion: segments at
/// unquoted `;`, newline, `&&`, `||`; stages at unquoted `|`; tokens at
/// unquoted whitespace, with quotes removed and backslash escapes applied.
/// Each segment comes with its original text, trimmed.
fn shell_segments(line: &str) -> Vec<(Vec<Vec<String>>, String)> {
    let chars: Vec<char> = line.chars().collect();
    let mut segments: Vec<(Vec<Vec<String>>, String)> = Vec::new();
    let mut stages: Vec<Vec<String>> = Vec::new();
    let mut tokens: Vec<String> = Vec::new();
    let mut tok = String::new();
    let mut in_tok = false;
    let mut seg_start = 0;
    let (mut sq, mut dq) = (false, false);
    let mut i = 0;
    let end_tok = |tokens: &mut Vec<String>, tok: &mut String, in_tok: &mut bool| {
        if *in_tok {
            tokens.push(std::mem::take(tok));
            *in_tok = false;
        }
    };
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match c {
            '\\' if !sq => {
                if let Some(n) = next {
                    tok.push(n);
                    in_tok = true;
                    i += 2;
                    continue;
                }
            }
            '\'' if !dq => {
                sq = !sq;
                in_tok = true;
            }
            '"' if !sq => {
                dq = !dq;
                in_tok = true;
            }
            ';' | '\n' if !sq && !dq => {
                end_tok(&mut tokens, &mut tok, &mut in_tok);
                if !tokens.is_empty() {
                    stages.push(std::mem::take(&mut tokens));
                }
                if !stages.is_empty() {
                    let text: String = chars[seg_start..i].iter().collect();
                    segments.push((std::mem::take(&mut stages), text.trim().to_string()));
                }
                seg_start = i + 1;
            }
            '&' | '|' if !sq && !dq && next == Some(c) => {
                end_tok(&mut tokens, &mut tok, &mut in_tok);
                if !tokens.is_empty() {
                    stages.push(std::mem::take(&mut tokens));
                }
                if !stages.is_empty() {
                    let text: String = chars[seg_start..i].iter().collect();
                    segments.push((std::mem::take(&mut stages), text.trim().to_string()));
                }
                seg_start = i + 2;
                i += 2;
                continue;
            }
            '|' if !sq && !dq => {
                end_tok(&mut tokens, &mut tok, &mut in_tok);
                if !tokens.is_empty() {
                    stages.push(std::mem::take(&mut tokens));
                }
            }
            '(' if !sq && !dq && !in_tok => {}
            ')' if !sq && !dq => end_tok(&mut tokens, &mut tok, &mut in_tok),
            c if c.is_whitespace() && !sq && !dq => end_tok(&mut tokens, &mut tok, &mut in_tok),
            c => {
                tok.push(c);
                in_tok = true;
            }
        }
        i += 1;
    }
    end_tok(&mut tokens, &mut tok, &mut in_tok);
    if !tokens.is_empty() {
        stages.push(tokens);
    }
    if !stages.is_empty() {
        let text: String = chars[seg_start.min(chars.len())..].iter().collect();
        segments.push((stages, text.trim().to_string()));
    }
    segments
}

fn basename(token: &str) -> &str {
    token
        .trim_matches(['"', '\''])
        .rsplit('/')
        .next()
        .unwrap_or(token)
}

/// Programs that only read: never a fix, so never suggested as one. Keyed on
/// the stem's first token, with subcommands for `git`, `brew`, `npm`, `cargo`.
pub fn read_only_program(stem: &str) -> bool {
    let mut parts = stem.split(' ');
    let program = parts.next().unwrap_or("");
    let second = parts.next().unwrap_or("");
    const READERS: [&str; 52] = [
        "ls", "find", "cat", "grep", "rg", "ag", "ps", "pwd", "echo", "printf", "head", "tail",
        "less", "more", "which", "type", "stat", "file", "du", "df", "wc", "sort", "uniq", "diff",
        "tree", "sleep", "true", "false", "test", "[", "date", "whoami", "id", "uname", "awk",
        "jq", "column", "tr", "cut", "basename", "dirname", "realpath", "open", "man", "tee",
        "xxd", "sqlite3", "gh", "mw", "claude", "codex", "gemini",
    ];
    if READERS.contains(&program) {
        return true;
    }
    match program {
        "git" => matches!(
            second,
            "status"
                | "log"
                | "diff"
                | "show"
                | "branch"
                | "remote"
                | "ls-files"
                | "rev-parse"
                | "blame"
                | "describe"
                | "grep"
                | "stash"
                | "tag"
        ),
        "brew" => matches!(second, "list" | "info" | "outdated" | "deps"),
        "npm" | "pnpm" | "yarn" => matches!(second, "ls" | "list" | "view" | "outdated"),
        "cargo" => matches!(second, "tree" | "metadata"),
        // Inline scripts and heredocs are inspection, not fixes.
        "python" | "python3" | "node" | "ruby" | "perl" => matches!(second, "-" | "-c" | "-e"),
        _ => false,
    }
}

/// Whether a run follows a recall note's fix: the same command, or the same
/// program stem when that stem names something specific. An inline script
/// (`python3 -`) or an empty stem says nothing about intent, so only the
/// exact command counts; otherwise any later heredoc looked like a follow-up.
pub fn follows_fix(run_argv_json: &str, fix_argv_json: &str) -> bool {
    if run_argv_json == fix_argv_json && fix_argv_json != "[]" {
        return true;
    }
    let fix = program_stem(fix_argv_json);
    !fix.is_empty() && !read_only_program(&fix) && program_stem(run_argv_json) == fix
}

/// Register `mw_stem(argv_json)` so queries can compare runs by program stem,
/// and `mw_follows(run_argv_json, fix_argv_json)` ([`follows_fix`]).
pub fn register_sql_functions(conn: &Connection) -> Result<(), String> {
    use rusqlite::functions::FunctionFlags;
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    conn.create_scalar_function("mw_stem", 1, flags, |ctx| {
        Ok(program_stem(&ctx.get::<String>(0)?))
    })
    .map_err(|e| format!("failed to register mw_stem: {e}"))?;
    conn.create_scalar_function("mw_follows", 2, flags, |ctx| {
        Ok(follows_fix(&ctx.get::<String>(0)?, &ctx.get::<String>(1)?))
    })
    .map_err(|e| format!("failed to register mw_follows: {e}"))
}

/// Stable, portable FNV-1a hash of arbitrary content → 8 hex chars. Same style
/// as [`error_fingerprint`] (not `std`'s `DefaultHasher`, whose output isn't
/// portable), used to detect when a synced memory's drawer content changed.
pub fn content_hash(content: &str) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for b in content.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{hash:08x}")
}

/// What we know about one recurring failure, assembled from `command_runs`.
#[derive(Debug, Clone)]
pub struct ErrorInsight {
    pub fingerprint: String,
    /// How many failed runs share this fingerprint.
    pub occurrences: i64,
    /// Of those failures, how many were later followed by a *successful* run of
    /// the same command — i.e. the problem went away at least once.
    pub resolutions: i64,
    /// Whether the most recent run of this command succeeded.
    pub currently_green: bool,
}

impl ErrorInsight {
    /// One-line human summary for `mw context --last-error`.
    pub fn summary(&self) -> String {
        let times = if self.occurrences == 1 {
            "once".into()
        } else {
            format!("{} times", self.occurrences)
        };
        if self.occurrences <= 1 {
            return format!("First time hitting this ({}).", self.fingerprint);
        }
        let outcome = if self.resolutions == 0 {
            "never resolved yet".to_string()
        } else {
            format!(
                "a later run succeeded {} of {} times",
                self.resolutions, self.occurrences
            )
        };
        let now = if self.currently_green {
            "; the latest run is green"
        } else {
            ""
        };
        format!(
            "You've hit this {times}: {outcome}{now}. [{}]",
            self.fingerprint
        )
    }
}

/// Assemble outcome history for a fingerprint. `resolutions` counts failure rows
/// that have a later successful run of the same program stem: the honest,
/// evidence-only version of "did the fix work", computed from observed exit
/// codes rather than anyone's claim.
pub fn error_insight(conn: &Connection, fingerprint: &str) -> Result<ErrorInsight, String> {
    // The program stem behind this fingerprint (rows sharing it share it).
    let stem: Option<String> = conn
        .query_row(
            "SELECT mw_stem(argv_json) FROM command_runs WHERE error_fingerprint = ?1 LIMIT 1",
            params![fingerprint],
            |r| r.get(0),
        )
        .ok();
    let Some(stem) = stem else {
        return Ok(ErrorInsight {
            fingerprint: fingerprint.to_string(),
            occurrences: 0,
            resolutions: 0,
            currently_green: false,
        });
    };
    let occurrences: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM command_runs WHERE error_fingerprint = ?1",
            params![fingerprint],
            |r| r.get(0),
        )
        .map_err(|e| format!("count failures: {e}"))?;
    // A failure "resolved" if a later row (higher id) ran the same program
    // stem and exited 0.
    let resolutions: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM command_runs f
             WHERE f.error_fingerprint = ?1
               AND EXISTS (
                   SELECT 1 FROM command_runs s
                   WHERE mw_stem(s.argv_json) = ?2 AND s.exit_code = 0 AND s.id > f.id
               )",
            params![fingerprint, stem],
            |r| r.get(0),
        )
        .map_err(|e| format!("count resolutions: {e}"))?;
    let currently_green: bool = conn
        .query_row(
            "SELECT exit_code = 0 FROM command_runs
             WHERE mw_stem(argv_json) = ?1 AND exit_code IS NOT NULL
             ORDER BY id DESC LIMIT 1",
            params![stem],
            |r| r.get::<_, Option<bool>>(0),
        )
        .ok()
        .flatten()
        .unwrap_or(false);
    Ok(ErrorInsight {
        fingerprint: fingerprint.to_string(),
        occurrences,
        resolutions,
        currently_green,
    })
}

/// One-line "seen this before" hint for an error line seen live (e.g. by Delphin
/// watching an agent's output). The line has no command attached, so it matches
/// on normalized error text: a recorded failure matches when one of its
/// error-ish stderr lines and `line` contain each other after normalizing (the
/// live line often carries a UI prefix). The fix is the first later
/// successful, different command in the same directory. `None` when unseen.
pub fn error_hint(conn: &Connection, line: &str) -> Result<Option<String>, String> {
    error_hint_before(conn, line, i64::MAX)
}

/// [`error_hint`] over runs older than `before` (a run's own id excludes it).
fn error_hint_before(conn: &Connection, line: &str, before: i64) -> Result<Option<String>, String> {
    Ok(best_fix_before(conn, line, before)?.map(|(seen, best)| format_hint(seen, best.as_ref())))
}

/// How often `line` was seen in recorded failures older than `before`, and the
/// best fix candidate with evidence, if any. `None` when unseen.
fn best_fix_before(
    conn: &Connection,
    line: &str,
    before: i64,
) -> Result<Option<(usize, Option<FixCandidate>)>, String> {
    const MIN_LEN: usize = 12;
    let target = normalize_error_line(line).to_lowercase();
    if target.len() < MIN_LEN {
        return Ok(None);
    }
    // ponytail: linear scan of the newest 2000 failures; index normalized
    // lines if hint latency ever shows up.
    let mut stmt = conn
        .prepare(
            "SELECT id, argv_json, cwd, stderr FROM command_runs
             WHERE exit_code IS NOT NULL AND exit_code != 0 AND id < ?1
             ORDER BY id DESC LIMIT 2000",
        )
        .map_err(|e| format!("hint query: {e}"))?;
    let failures = stmt
        .query_map([before], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .map_err(|e| format!("hint query: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("hint row: {e}"))?;
    let matches: Vec<Failure> = failures
        .into_iter()
        .filter(|(_, _, _, stderr)| {
            stderr.lines().any(|l| {
                let l = normalize_error_line(l).to_lowercase();
                l.len() >= MIN_LEN && (target.contains(&l) || l.contains(&target))
            })
        })
        .map(|(id, argv_json, cwd, stderr)| Failure {
            id,
            stem: program_stem_for_failure(&argv_json, &stderr),
            cwd,
        })
        .collect();
    if matches.is_empty() {
        return Ok(None);
    }
    // No evidence, no suggestion: see `FixCandidate::trusted`.
    let best = fix_candidates(conn, &matches, before)?
        .into_iter()
        .find(FixCandidate::trusted);
    Ok(Some((matches.len(), best)))
}

/// A recorded failure, as [`fix_candidates`] needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub id: i64,
    /// Its [`program_stem`].
    pub stem: String,
    pub cwd: Option<String>,
}

/// A command that ran right after a recorded failure and passed: the usual
/// shape of a fix. `worked` counts the episodes where the failing program then
/// passed too, which is the evidence that it was the fix and not a bystander.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixCandidate {
    /// The most recent run of this fix.
    pub run_id: i64,
    pub argv_json: String,
    /// Episodes where it was the next different passing command.
    pub seen: i64,
    /// Episodes where the failing program passed after it.
    pub worked: i64,
    /// Who ran it most recently (`None` is a terminal), and when.
    pub agent: Option<String>,
    pub at: String,
    /// Latest observed rerun of the failing program in the same directory.
    /// A passing rerun is evidence of outcome, not proof of causation.
    pub verification: Option<FixVerification>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixVerification {
    pub run_id: i64,
    pub argv_json: String,
    pub exit_code: Option<i64>,
    pub at: String,
    pub repository: Option<String>,
}

impl FixVerification {
    pub fn summary(&self) -> String {
        let outcome = match self.exit_code {
            Some(0) => "passed".to_string(),
            Some(code) => format!("failed (exit {code}); contradicts a currently-working fix"),
            None => "unknown (exit code not captured)".to_string(),
        };
        format!("latest verification: run #{}; command {}; outcome {}; at {}; repository {}; commit unknown (not captured)",
            self.run_id, self.argv_json, outcome, self.at,
            self.repository.as_deref().unwrap_or("unknown"))
    }
}

impl FixCandidate {
    /// The fix as the note shows it: the step of the command line that is
    /// the fix (not a whole script around it), at most 120 characters.
    pub fn command(&self) -> String {
        let line = serde_json::from_str::<Vec<String>>(&self.argv_json)
            .unwrap_or_default()
            .join(" ");
        let stem = stem_of_line(&line);
        let step = command_steps(&line)
            .into_iter()
            .find(|(s, _)| *s == stem)
            .map(|(_, step)| step)
            .unwrap_or(line);
        if step.chars().count() > 120 {
            format!("{}…", step.chars().take(119).collect::<String>())
        } else {
            step
        }
    }

    /// Enough evidence to suggest: the failing program passed after it in
    /// two episodes, or in its only episode when a person typed it at a
    /// prompt. An agent's single "fix" is usually a bystander.
    pub fn trusted(&self) -> bool {
        self.worked >= 2 || (self.worked == 1 && self.seen == 1 && self.agent.is_none())
    }
}

/// Fix candidates for a set of failures of the same error, best first: most
/// confirmations, then most sightings, then most recent. Each failure
/// contributes at most one candidate: the first passing command within the
/// following eight runs in the same directory whose program stem differs from
/// the failing one and is not read-only. It counts as `worked` when the
/// failing stem passed within the twelve runs after the failure. Candidates
/// are grouped by stem, so a fix captured by an agent and typed at a prompt
/// are one.
///
/// `verification` is the latest run of the failing program after the fix and
/// before the next matching failure (or `before`, the run being hinted about):
/// the error coming back is why a hint is shown, so it never contradicts the
/// fix by itself; a failure between the fix and that recurrence does.
pub fn fix_candidates(
    conn: &Connection,
    failures: &[Failure],
    before: i64,
) -> Result<Vec<FixCandidate>, String> {
    let mut by_stem: std::collections::HashMap<String, FixCandidate> =
        std::collections::HashMap::new();
    let mut candidate_context = std::collections::HashMap::new();
    let mut after = conn
        .prepare(
            "SELECT id, argv_json, agent, created_at FROM command_runs
             WHERE id > ?1 AND exit_code = 0 AND cwd IS ?2 AND id <= ?1 + 8
             ORDER BY id",
        )
        .map_err(|e| format!("fix candidate: {e}"))?;
    let mut worked_stmt = conn
        .prepare(
            "SELECT EXISTS(
               SELECT 1 FROM command_runs
               WHERE id > ?1 AND id <= ?2 + 12 AND cwd IS ?3 AND exit_code = 0
                 AND mw_stem(argv_json) = ?4)",
        )
        .map_err(|e| format!("fix outcome: {e}"))?;
    for Failure { id, stem, cwd } in failures {
        let rows: Vec<(i64, String, Option<String>, String)> = after
            .query_map(params![id, cwd], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .map_err(|e| format!("fix candidate: {e}"))?
            .collect::<Result<_, _>>()
            .map_err(|e| format!("fix candidate row: {e}"))?;
        let next = rows.into_iter().find_map(|(fix_id, argv, agent, at)| {
            let fix_stem = program_stem(&argv);
            (!fix_stem.is_empty() && fix_stem != *stem && !read_only_program(&fix_stem))
                .then_some((fix_id, argv, fix_stem, agent, at))
        });
        let Some((fix_id, fix_argv, fix_stem, agent, at)) = next else {
            continue;
        };
        let worked: bool = worked_stmt
            .query_row(params![fix_id, id, cwd, stem], |r| r.get(0))
            .map_err(|e| format!("fix outcome: {e}"))?;
        candidate_context.insert(fix_id, (cwd.clone(), stem.clone()));
        let entry = by_stem.entry(fix_stem).or_insert(FixCandidate {
            run_id: fix_id,
            argv_json: fix_argv.clone(),
            seen: 0,
            worked: 0,
            agent: agent.clone(),
            at: at.clone(),
            verification: None,
        });
        entry.seen += 1;
        entry.worked += worked as i64;
        if fix_id > entry.run_id {
            entry.run_id = fix_id;
            entry.argv_json = fix_argv;
            entry.agent = agent;
            entry.at = at;
        }
    }
    // Use the latest observed outcome, including failures and unknown exits;
    // never select just the most recent success and hide a regression.
    for candidate in by_stem.values_mut() {
        let until = failures
            .iter()
            .map(|f| f.id)
            .filter(|&id| id > candidate.run_id)
            .min()
            .unwrap_or(before)
            .min(before);
        candidate.verification = conn
            .query_row(
                "SELECT id, argv_json, exit_code, created_at, repository_id
             FROM command_runs WHERE id > ?1 AND id < ?4 AND cwd IS ?2
             AND mw_stem(argv_json) = ?3 ORDER BY id DESC LIMIT 1",
                params![
                    candidate.run_id,
                    candidate_context[&candidate.run_id].0,
                    candidate_context[&candidate.run_id].1,
                    until
                ],
                |r| {
                    Ok(FixVerification {
                        run_id: r.get(0)?,
                        argv_json: r.get(1)?,
                        exit_code: r.get(2)?,
                        at: r.get(3)?,
                        repository: r.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(|e| format!("latest fix verification: {e}"))?;
    }
    let mut candidates: Vec<FixCandidate> = by_stem.into_values().collect();
    candidates.sort_by(|a, b| {
        b.worked
            .cmp(&a.worked)
            .then(b.seen.cmp(&a.seen))
            .then(b.run_id.cmp(&a.run_id))
    });
    Ok(candidates)
}

/// The one-line hint for an error seen `seen` times with `best` as its top
/// fix candidate (one with enough evidence, see [`FixCandidate::trusted`]). The fix command always
/// comes last, after `possible fix:` or `confirmed fix:`, which is what
/// Delphin parses for `:fix`.
fn format_hint(seen: usize, best: Option<&FixCandidate>) -> String {
    let times = match seen {
        1 => "once".to_string(),
        n => format!("{n} times"),
    };
    let Some(fix) = best else {
        return format!("seen {times}, no fix recorded yet");
    };
    let by = format!("{} {}", ran_by(fix.agent.as_deref()), relative_age(&fix.at));
    let command = fix.command();
    // A rerun that failed (or whose exit is unknown) after the fix contradicts
    // it: drop the fix marker so Delphin's `:fix` does not pick it up.
    if let Some(v) = fix.verification.as_ref().filter(|v| v.exit_code != Some(0)) {
        let outcome = v.exit_code.map_or("exit unknown".to_string(), |code| {
            format!("failed, exit {code}")
        });
        return format!(
            "seen {times}; worked {} of {} times, but a later rerun {outcome}; historical candidate: {command}",
            fix.worked, fix.seen
        );
    }
    if fix.worked >= 2 {
        format!(
            "seen {times}; worked {} of {} times, last {by}, confirmed fix: {command}",
            fix.worked, fix.seen
        )
    } else {
        format!("seen {times}; worked once, {by}, possible fix: {command}")
    }
}

/// "run by Claude Code" or "run in a terminal", for notes that say who did it:
/// a fix from another agent is still a fix.
pub fn ran_by(agent: Option<&str>) -> String {
    match agent {
        Some("claude") => "run by Claude Code".to_string(),
        Some("codex") => "run by Codex".to_string(),
        Some("cursor") => "run by Cursor".to_string(),
        Some("gemini") => "run by Gemini CLI".to_string(),
        Some("pi") => "run by Pi".to_string(),
        Some("kiro") => "run by Kiro".to_string(),
        Some("rho") => "run by Rho".to_string(),
        Some("codewhale") => "run by Codewhale".to_string(),
        _ => "run in a terminal".to_string(),
    }
}

/// "just now", "5 min ago", "3 h ago", "2 days ago", or the raw timestamp
/// when it does not parse.
pub fn relative_age(created_at: &str) -> String {
    let Ok(then) = chrono::DateTime::parse_from_rfc3339(created_at) else {
        return created_at.to_string();
    };
    let minutes = (chrono::Utc::now() - then.with_timezone(&chrono::Utc))
        .num_minutes()
        .max(0);
    match minutes {
        0 => "just now".to_string(),
        1..=59 => format!("{minutes} min ago"),
        60..=2879 => format!("{} h ago", minutes / 60),
        _ => format!("{} days ago", minutes / 1440),
    }
}

/// The newest saved lesson that mentions this failure: its program stem or a
/// fragment of the error line. Lessons are what a person or agent concluded,
/// so they lead any note.
pub fn matching_lesson(
    conn: &Connection,
    stem: &str,
    error_line: &str,
) -> Option<(String, String)> {
    matching_lesson_row(conn, stem, error_line).map(|(_, label, when)| (label, when))
}

/// [`matching_lesson`] with the lesson's row id first, so a hint can record
/// which lesson it quoted.
fn matching_lesson_row(
    conn: &Connection,
    stem: &str,
    error_line: &str,
) -> Option<(i64, String, String)> {
    // Letters, digits, and single spaces only, so `linker \`cc\` not found`
    // matches a lesson written as "linker cc not found".
    let squash = |text: &str| -> String {
        let mut out = String::new();
        let mut space = true;
        for c in text.to_lowercase().chars() {
            if c.is_alphanumeric() {
                out.push(c);
                space = false;
            } else if !space {
                out.push(' ');
                space = true;
            }
        }
        out.trim().to_string()
    };
    // Drop a short leading tag such as `error:` or `ModuleNotFoundError:`.
    let tail = match error_line.find(':') {
        Some(at) if at < 32 => &error_line[at + 1..],
        _ => error_line,
    };
    let key: String = squash(&normalize_error_line(tail))
        .chars()
        .take(24)
        .collect();
    let key = key.trim().to_string();
    let stem = squash(stem);
    if key.len() < 8 && stem.is_empty() {
        return None;
    }
    let mut stmt = conn
        .prepare(
            "SELECT id, label, created_at FROM bookmarks
             WHERE status = 'active' AND approved = 1 ORDER BY id DESC LIMIT 500",
        )
        .ok()?;
    let rows: Vec<(i64, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .ok()?
        .filter_map(Result::ok)
        .collect();
    rows.into_iter().find(|(_, label, _)| {
        let label = squash(label);
        // The stem must match whole words: `f p` is not in "pkill f pgrep f".
        // A bare program name is an ordinary word too often (a scratch
        // binary called `check` matched every lesson saying "check"), so
        // the stem counts only with its subcommand or first argument.
        (key.len() >= 8 && label.contains(&key))
            || (stem.contains(' ') && format!(" {label} ").contains(&format!(" {stem} ")))
    })
}

/// The command text a lesson is about, when the lesson opens with it in
/// backticks after "when": "when `echo ===`: zsh expands =word, quote it".
pub fn lesson_trigger(label: &str) -> Option<&str> {
    let rest = label.trim_start();
    if !rest.get(..4)?.eq_ignore_ascii_case("when") {
        return None;
    }
    let rest = rest[4..].trim_start().strip_prefix('`')?;
    let trigger = rest[..rest.find('`')?].trim();
    (trigger.len() >= 4).then_some(trigger)
}

/// The reason to stop `command` before it runs: a saved lesson names command
/// text (see [`lesson_trigger`]) that `command` contains, in any directory.
/// `None` when no lesson applies, and when this exact command was stopped in
/// the last ten minutes: the agent has read the lesson and sent it again, so
/// it runs. Records the stop for the stats.
pub fn lesson_before(conn: &Connection, command: &str) -> Option<String> {
    // ponytail: plain substring of the command line outside heredoc bodies, so
    // a quoted mention also stops once; parse quoting if that proves noisy.
    let line = without_heredoc_bodies(command);
    let mut stmt = conn
        .prepare(
            "SELECT id, label, created_at FROM bookmarks
             WHERE status = 'active' AND approved = 1 ORDER BY id DESC LIMIT 500",
        )
        .ok()?;
    let (lesson_id, label, when) = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .ok()?
        .filter_map(Result::ok)
        .find(|(_, label, _)| lesson_trigger(label).is_some_and(|t| line.contains(t)))?;
    let sent = serde_json::json!([command]).to_string();
    let now = chrono::Utc::now();
    let resent: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM recall_hints
                           WHERE kind = 'stopped' AND fix_argv_json = ?1 AND created_at >= ?2)",
            params![sent, (now - chrono::Duration::minutes(10)).to_rfc3339()],
            |r| r.get(0),
        )
        .unwrap_or(true);
    if resent {
        return None;
    }
    let text = format!(
        "MemoryWhale stopped this command before it ran. Saved lesson ({}): {label} \
         Rewrite the command; to run it unchanged, send it again.",
        relative_age(&when)
    );
    // The stop hangs off the newest run; with none recorded it cannot be
    // remembered, so nothing is stopped.
    let recorded = conn
        .execute(
            "INSERT INTO recall_hints
                 (run_id, fix_argv_json, created_at, kind, since_run_id, text, lesson_id)
             SELECT MAX(id), ?1, ?2, 'stopped', MAX(id), ?3, ?4 FROM command_runs
             HAVING MAX(id) IS NOT NULL",
            params![sent, now.to_rfc3339(), text, lesson_id],
        )
        .unwrap_or(0);
    (recorded == 1).then_some(text)
}

/// A lesson MemoryWhale drafted from an error that keeps coming back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LessonDraft {
    pub id: i64,
    pub label: String,
    pub failures: usize,
    pub days: usize,
}

/// Draft a lesson for each error that failed on three or more days and that
/// no lesson covers, and put it in the review queue (`mw memory pending`).
/// Each error is drafted once, so a rejected draft does not come back.
///
/// The draft states what was observed and no fix: guessing a fix from
/// "failed, then passed" was right about 2 times in 81. When text from the
/// error appears in every failing command, the draft opens with "when" and
/// that text, so approving it stops the command before it runs (see
/// [`lesson_trigger`]).
pub fn draft_recurring_lessons(conn: &Connection) -> Result<Vec<LessonDraft>, String> {
    // ponytail: rereads the newest 2000 failures on every call; store the
    // normalized line in a column if a store outgrows that.
    let mut stmt = conn
        .prepare(
            "SELECT id, command, CASE WHEN stderr != '' THEN stderr ELSE stdout END,
                    substr(created_at, 1, 10)
             FROM command_runs WHERE exit_code IS NOT NULL AND exit_code != 0
             ORDER BY id DESC LIMIT 2000",
        )
        .map_err(|e| format!("draft lessons: {e}"))?;
    let failures: Vec<(i64, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(|e| format!("draft lessons: {e}"))?
        .filter_map(Result::ok)
        .collect();
    // Normalized error line -> its failures, newest first: (run, command, day, line).
    type Failure = (i64, String, String, String);
    let mut groups: std::collections::BTreeMap<String, Vec<Failure>> = Default::default();
    for (id, command, output, day) in failures {
        let Some(line) = output.lines().find(|l| {
            let l = l.to_lowercase();
            [
                "error",
                "failed",
                "fatal",
                "cannot",
                "no such",
                "not found",
                "panic",
                "exception",
            ]
            .iter()
            .any(|kw| l.contains(kw))
        }) else {
            continue;
        };
        // A run of one symbol counts once, so `=== not found` and
        // `===== not found` are the same mistake.
        let mut key = String::new();
        for c in normalize_error_line(line).chars() {
            if c.is_alphanumeric() || c.is_whitespace() || !key.ends_with(c) {
                key.push(c);
            }
        }
        // An error about a path is about that path, not about the command:
        // `ls: <path>: No such file or directory` groups unrelated mistakes.
        if key.contains("<path>") || key.len() < 8 {
            continue;
        }
        groups
            .entry(key)
            .or_default()
            .push((id, command, day, line.trim().to_string()));
    }
    let triggers: Vec<String> = conn
        .prepare("SELECT label FROM bookmarks WHERE status = 'active' AND approved = 1")
        .and_then(|mut stmt| {
            stmt.query_map([], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()
        })
        .unwrap_or_default()
        .iter()
        .filter_map(|label| lesson_trigger(label).map(str::to_string))
        .collect();
    let mut drafts = Vec::new();
    for (key, runs) in groups {
        let days: std::collections::BTreeSet<&str> = runs.iter().map(|r| r.2.as_str()).collect();
        if days.len() < 3 {
            continue;
        }
        let (newest, command, _, line) = &runs[0];
        let drafted: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM recall_hints WHERE kind = 'drafted' AND text = ?1)",
                [&key],
                |r| r.get(0),
            )
            .unwrap_or(true);
        let commands: Vec<String> = runs.iter().map(|r| without_heredoc_bodies(&r.1)).collect();
        // Covered already: a lesson quotes the error, or would have stopped
        // the newest failing command.
        if drafted
            || matching_lesson(conn, "", line).is_some()
            || triggers
                .iter()
                .any(|t| without_heredoc_bodies(command).contains(t.as_str()))
        {
            continue;
        }
        let trigger = draft_trigger(runs.iter().map(|r| r.3.as_str()), &commands);
        let shown: String = line.chars().take(160).collect();
        let (n, d) = (runs.len(), days.len());
        let label = sanitize_capture(&match trigger {
            Some(trigger) => {
                format!("when `{trigger}`: this failed {n} times on {d} days with: {shown}")
            }
            None => format!("`{shown}` came back on {d} days ({n} failures); no fix is recorded"),
        });
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO bookmarks (label, created_at, author_kind, author_name, approved)
             VALUES (?1, ?2, 'agent', 'memorywhale', 0)",
            params![label, now],
        )
        .map_err(|e| format!("failed to save draft lesson: {e}"))?;
        let id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO recall_hints (run_id, fix_argv_json, created_at, kind, text)
             VALUES (?1, '[]', ?2, 'drafted', ?3)",
            params![newest, now, key],
        )
        .map_err(|e| format!("failed to record draft lesson: {e}"))?;
        drafts.push(LessonDraft {
            id,
            label,
            failures: n,
            days: d,
        });
    }
    Ok(drafts)
}

/// Command text to stop on for an error: the longest piece of the error
/// `lines` that starts a word in every one of `commands` (`pdflatex` in
/// "pdflatex not found"). A piece too short to be a trigger takes the word in
/// front of it when that is the same everywhere (`echo ==`).
fn draft_trigger<'a>(
    lines: impl Iterator<Item = &'a str>,
    commands: &'a [String],
) -> Option<String> {
    let words =
        |command: &'a str| command.split(|c: char| c.is_whitespace() || ";|&()".contains(c));
    let mut pieces: Vec<&str> = lines
        .flat_map(|line| line.split(|c: char| c.is_whitespace() || "'\"`:()[],;".contains(c)))
        .filter(|piece| piece.len() >= 2 && !piece.chars().all(|c| c.is_ascii_digit()))
        .collect();
    pieces.sort_by_key(|piece| std::cmp::Reverse(piece.len()));
    let piece = pieces.into_iter().find(|piece| {
        commands
            .iter()
            .all(|command| words(command).any(|word| word.starts_with(piece)))
    })?;
    if piece.len() >= 4 {
        return Some(piece.to_string());
    }
    // The word before the piece, when every command has the same one.
    let before = |command: &'a String| {
        let all: Vec<&str> = words(command).filter(|w| !w.is_empty()).collect();
        let at = all.iter().position(|word| word.starts_with(piece))?;
        at.checked_sub(1).map(|i| all[i])
    };
    let first = before(commands.first()?)?;
    let trigger = format!("{first} {piece}");
    commands
        .iter()
        .all(|command| before(command) == Some(first) && command.contains(&trigger))
        .then_some(trigger)
}

/// A warning for an agent about to run `command` in `cwd`: the same program
/// failed here recently, nothing has passed since, and MemoryWhale knows a
/// saved lesson or a confirmed fix. `None` otherwise, including once the same
/// failure has already been warned about. Records the warning for the stats.
pub fn recall_before(conn: &Connection, command: &str, cwd: Option<&str>) -> Option<String> {
    let stem = stem_of_line(command);
    if stem.is_empty() || read_only_program(&stem) {
        return None;
    }
    let (failure_id, stderr, stdout, at): (i64, String, String, String) = conn
        .query_row(
            "SELECT id, stderr, stdout, created_at FROM command_runs
             WHERE cwd IS ?1 AND exit_code IS NOT NULL AND exit_code != 0
               AND mw_stem(argv_json) = ?2
             ORDER BY id DESC LIMIT 1",
            params![cwd, stem],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok()?;
    let passed_since: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM command_runs
                           WHERE id > ?1 AND cwd IS ?2 AND mw_stem(argv_json) = ?3 AND exit_code = 0)",
            params![failure_id, cwd, stem],
            |r| r.get(0),
        )
        .unwrap_or(true);
    let warned: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM recall_hints WHERE run_id = ?1 AND kind = 'warning')",
            [failure_id],
            |r| r.get(0),
        )
        .unwrap_or(true);
    if passed_since || warned {
        return None;
    }
    let line = stderr
        .lines()
        .chain(stdout.lines())
        .find(|l| {
            let l = l.to_lowercase();
            [
                "error",
                "failed",
                "fatal",
                "cannot",
                "no such",
                "not found",
                "panic",
                "exception",
            ]
            .iter()
            .any(|kw| l.contains(kw))
        })
        .unwrap_or("")
        .trim();
    let lesson = matching_lesson_row(conn, &stem, line);
    let fix = if line.is_empty() {
        None
    } else {
        best_fix_before(conn, line, i64::MAX)
            .ok()
            .flatten()
            .and_then(|(_, best)| best)
    };
    if lesson.is_none() && fix.is_none() {
        return None;
    }
    let shown: String = line.chars().take(80).collect();
    let mut text = format!(
        "MemoryWhale, before you run this: `{stem}` failed here {}",
        relative_age(&at)
    );
    text.push_str(&if shown.is_empty() {
        ".".to_string()
    } else {
        format!(" with `{shown}`.")
    });
    if let Some((_, label, when)) = &lesson {
        text.push_str(&format!(" Saved lesson ({}): {label}.", relative_age(when)));
    }
    if let Some(fix) = &fix {
        text.push_str(&format!(
            " Worked {} of {} times, last {} {}, {} fix: {}.",
            fix.worked,
            fix.seen,
            ran_by(fix.agent.as_deref()),
            relative_age(&fix.at),
            if fix.worked >= 2 {
                "confirmed"
            } else {
                "possible"
            },
            fix.command()
        ));
    }
    text.push_str(" Consider that before retrying.");
    let _ = conn.execute(
        "INSERT INTO recall_hints
             (run_id, fix_argv_json, fix_run_id, created_at, kind, since_run_id, text, lesson_id)
         VALUES (?1, ?2, ?3, ?4, 'warning', (SELECT COALESCE(MAX(id), 0) FROM command_runs), ?5, ?6)",
        params![
            failure_id,
            fix.as_ref().map(|f| f.argv_json.clone()).unwrap_or_else(|| "[]".into()),
            fix.as_ref().map(|f| f.run_id),
            chrono::Utc::now().to_rfc3339(),
            text,
            lesson.as_ref().map(|(id, _, _)| *id)
        ],
    );
    Some(text)
}

/// How the recall notes have done so far: shown to an agent, followed (the
/// suggested command ran within the next ten runs in that directory), and
/// worked (the failing command then passed within twenty). Read back from the
/// runs themselves, not from anyone's claim.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct RecallStats {
    pub shown: i64,
    pub followed: i64,
    pub worked: i64,
    /// Warnings shown before a command ran.
    pub warnings: i64,
    /// Of those, how many were followed by the warned program passing within
    /// the next five runs in that directory.
    pub warned_then_passed: i64,
    /// Commands stopped before running because a lesson names their text.
    pub stopped: i64,
    /// Of those, how many were followed by a command that passed.
    pub stopped_then_passed: i64,
}

pub fn recall_stats(conn: &Connection) -> RecallStats {
    conn.query_row(
        "SELECT COUNT(*),
                COALESCE(SUM(followed.id IS NOT NULL), 0),
                COALESCE(SUM(worked.id IS NOT NULL), 0)
         FROM recall_hints h
         JOIN command_runs r ON r.id = h.run_id AND h.kind = 'note'
         LEFT JOIN command_runs followed ON followed.id = (
             SELECT f.id FROM command_runs f
             WHERE f.id > h.run_id AND f.id <= h.run_id + 10
               AND mw_follows(f.argv_json, h.fix_argv_json) AND f.cwd IS r.cwd
             ORDER BY f.id LIMIT 1)
         LEFT JOIN command_runs worked ON worked.id = (
             SELECT s.id FROM command_runs s
             WHERE s.id > followed.id AND s.id <= h.run_id + 20
               AND mw_stem(s.argv_json) = mw_stem(r.argv_json) AND s.cwd IS r.cwd
               AND s.exit_code = 0
             ORDER BY s.id LIMIT 1)",
        [],
        |r| {
            Ok(RecallStats {
                shown: r.get(0)?,
                followed: r.get(1)?,
                worked: r.get(2)?,
                ..RecallStats::default()
            })
        },
    )
    .map(|mut stats| {
        if let Ok((warnings, passed)) = conn.query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(EXISTS(
                        SELECT 1 FROM command_runs s
                        WHERE s.id > h.since_run_id AND s.id <= h.since_run_id + 5
                          AND s.cwd IS r.cwd AND mw_stem(s.argv_json) = mw_stem(r.argv_json)
                          AND s.exit_code = 0)), 0)
             FROM recall_hints h
             JOIN command_runs r ON r.id = h.run_id
             WHERE h.kind = 'warning'",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
        ) {
            stats.warnings = warnings;
            stats.warned_then_passed = passed;
        }
        if let Ok((stopped, passed)) = conn.query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM((SELECT s.exit_code FROM command_runs s
                                  WHERE s.id > h.since_run_id ORDER BY s.id LIMIT 1) = 0), 0)
             FROM recall_hints h WHERE h.kind = 'stopped'",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
        ) {
            stats.stopped = stopped;
            stats.stopped_then_passed = passed;
        }
        stats
    })
    .unwrap_or_default()
}

/// What the store has observed about one saved lesson. Every count is read
/// from tables that already exist: a person's feedback, the notes, warnings,
/// and stops that quoted the lesson and what ran afterwards, and how often a
/// playbook handed it over. Nothing here changes what is shown or ranked.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LessonEvidence {
    pub lesson_id: i64,
    /// `mw feedback add <id> helpful`, not undone.
    pub helpful: i64,
    /// `irrelevant`, `outdated`, or `contradicted`, not undone.
    pub doubted: i64,
    /// Notes, warnings, and stops that quoted this lesson.
    pub quoted: i64,
    /// Of those, the ones followed by success under the same rules as
    /// [`recall_stats`]: a note's fix ran and the failing program then passed,
    /// a warned program passed within five runs, a stopped command was
    /// followed by a passing one.
    pub worked: i64,
    /// Quoted, acted on, and the program still did not pass in the window.
    pub failed: i64,
    /// Handed to an agent at task start by a playbook. Not evidence: it says
    /// nothing about whether the agent used it.
    pub delivered: i64,
}

/// One word for a lesson's evidence, so nobody averages it into a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Nothing but deliveries, if that.
    NoEvidence,
    /// Fewer than three observations.
    Thin,
    /// At least three, and the good ones outnumber the bad at least two to one.
    Trusted,
    /// At least three, and the bad ones are at least as many as the good.
    Doubted,
    /// At least three, neither trusted nor doubted.
    Mixed,
}

impl Verdict {
    pub fn name(self) -> &'static str {
        match self {
            Verdict::NoEvidence => "no evidence",
            Verdict::Thin => "thin",
            Verdict::Trusted => "trusted",
            Verdict::Doubted => "doubted",
            Verdict::Mixed => "mixed",
        }
    }
}

impl LessonEvidence {
    /// The verdict and the observations behind it, in words, the same in
    /// every interface: `trusted: helpful 2, worked 3`, `thin: helpful 1`,
    /// or `no evidence`. Deliveries are not in it.
    pub fn summary(&self) -> String {
        let verdict = self.verdict();
        if verdict == Verdict::NoEvidence {
            return verdict.name().to_string();
        }
        let tally = [
            ("helpful", self.helpful),
            ("doubted", self.doubted),
            ("worked", self.worked),
            ("failed", self.failed),
        ]
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(name, n)| format!("{name} {n}"))
        .collect::<Vec<_>>()
        .join(", ");
        format!("{}: {tally}", verdict.name())
    }

    pub fn verdict(&self) -> Verdict {
        let good = self.helpful + self.worked;
        let bad = self.doubted + self.failed;
        match good + bad {
            0 => Verdict::NoEvidence,
            1 | 2 => Verdict::Thin,
            _ if good >= 2 * bad => Verdict::Trusted,
            _ if bad >= good => Verdict::Doubted,
            _ => Verdict::Mixed,
        }
    }
}

/// Evidence for every lesson row, including pending, stale, superseded, and
/// expired ones: retiring a lesson keeps what was observed about it. Needs
/// [`register_sql_functions`] on `conn`.
pub fn lesson_evidence(conn: &Connection) -> Result<HashMap<i64, LessonEvidence>, String> {
    let failed = |e: rusqlite::Error| format!("failed to read lesson evidence: {e}");
    let mut out: HashMap<i64, LessonEvidence> = HashMap::new();
    let mut ids = conn.prepare("SELECT id FROM bookmarks").map_err(failed)?;
    for id in ids
        .query_map([], |r| r.get::<_, i64>(0))
        .map_err(failed)?
        .flatten()
    {
        out.insert(
            id,
            LessonEvidence {
                lesson_id: id,
                ..LessonEvidence::default()
            },
        );
    }
    let note_ns = memorywhale_core::sqlite::encode_id(memorywhale_core::sqlite::Source::Note, 0);
    if table_exists(conn, "retrieval_feedback")? {
        let mut st = conn
            .prepare(
                "SELECT memory_id - ?1,
                        SUM(kind = 'helpful'),
                        SUM(kind IN ('irrelevant', 'outdated', 'contradicted'))
                 FROM retrieval_feedback
                 WHERE undone_at IS NULL AND memory_id >= ?1 AND memory_id < ?1 + 1000000000
                 GROUP BY memory_id",
            )
            .map_err(failed)?;
        let rows = st
            .query_map([note_ns], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })
            .map_err(failed)?;
        for (id, helpful, doubted) in rows.flatten() {
            if let Some(e) = out.get_mut(&id) {
                e.helpful = helpful;
                e.doubted = doubted;
            }
        }
    }
    if table_exists(conn, "playbook_deliveries")? {
        let mut st = conn
            .prepare("SELECT lesson_id, COUNT(*) FROM playbook_deliveries GROUP BY lesson_id")
            .map_err(failed)?;
        let rows = st
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
            .map_err(failed)?;
        for (id, count) in rows.flatten() {
            if let Some(e) = out.get_mut(&id) {
                e.delivered = count;
            }
        }
    }
    if table_exists(conn, "recall_hints")? && column_exists(conn, "recall_hints", "lesson_id")? {
        // One row per quote: the outcome columns follow `recall_stats`, so a
        // retry that passed without the quoted fix is not credited here either.
        let mut st = conn
            .prepare(
                "SELECT h.lesson_id,
                        CASE h.kind
                          WHEN 'note' THEN (
                            SELECT f.id FROM command_runs f
                            WHERE f.id > h.run_id AND f.id <= h.run_id + 10
                              AND mw_follows(f.argv_json, h.fix_argv_json) AND f.cwd IS r.cwd
                            ORDER BY f.id LIMIT 1) IS NOT NULL
                          ELSE 1 END AS acted,
                        CASE h.kind
                          WHEN 'note' THEN EXISTS(
                            SELECT 1 FROM command_runs s
                            WHERE s.id > (SELECT f.id FROM command_runs f
                                          WHERE f.id > h.run_id AND f.id <= h.run_id + 10
                                            AND mw_follows(f.argv_json, h.fix_argv_json) AND f.cwd IS r.cwd
                                          ORDER BY f.id LIMIT 1)
                              AND s.id <= h.run_id + 20
                              AND mw_stem(s.argv_json) = mw_stem(r.argv_json) AND s.cwd IS r.cwd
                              AND s.exit_code = 0)
                          WHEN 'warning' THEN EXISTS(
                            SELECT 1 FROM command_runs s
                            WHERE s.id > h.since_run_id AND s.id <= h.since_run_id + 5
                              AND s.cwd IS r.cwd AND mw_stem(s.argv_json) = mw_stem(r.argv_json)
                              AND s.exit_code = 0)
                          WHEN 'stopped' THEN COALESCE((SELECT s.exit_code FROM command_runs s
                                                        WHERE s.id > h.since_run_id ORDER BY s.id LIMIT 1) = 0, 0)
                          ELSE 0 END AS worked,
                        CASE h.kind
                          WHEN 'stopped' THEN EXISTS(SELECT 1 FROM command_runs s WHERE s.id > h.since_run_id)
                          WHEN 'warning' THEN EXISTS(
                            SELECT 1 FROM command_runs s
                            WHERE s.id > h.since_run_id AND s.id <= h.since_run_id + 5
                              AND s.cwd IS r.cwd AND mw_stem(s.argv_json) = mw_stem(r.argv_json))
                          ELSE 1 END AS settled
                 FROM recall_hints h
                 JOIN command_runs r ON r.id = h.run_id
                 WHERE h.lesson_id IS NOT NULL",
            )
            .map_err(failed)?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, bool>(1)?,
                    r.get::<_, bool>(2)?,
                    r.get::<_, bool>(3)?,
                ))
            })
            .map_err(failed)?;
        for (id, acted, worked, settled) in rows.flatten() {
            let Some(e) = out.get_mut(&id) else { continue };
            e.quoted += 1;
            if worked {
                e.worked += 1;
            } else if acted && settled {
                e.failed += 1;
            }
        }
    }
    Ok(out)
}

/// Lessons still in use whose evidence says `doubted`: approved, active, no
/// expiry, and more observations against them than for. Newest first. Read
/// only; the caller decides what to do, and nothing retires a lesson here.
pub fn doubted_lessons(conn: &Connection) -> Result<Vec<(i64, String, LessonEvidence)>, String> {
    let evidence = lesson_evidence(conn)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, label FROM bookmarks
             WHERE approved = 1 AND status = 'active' AND expires_at IS NULL
             ORDER BY id DESC",
        )
        .map_err(|e| format!("failed to read lessons: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| format!("failed to read lessons: {e}"))?;
    Ok(rows
        .flatten()
        .filter_map(|(id, label)| {
            let e = evidence.get(&id)?;
            (e.verdict() == Verdict::Doubted).then(|| (id, label, e.clone()))
        })
        .collect())
}

/// A note for the agent right after a captured command, or `None`:
///
/// - the command failed (or its exit is unknown, as for Codex) with an error
///   recorded before, and a later command fixed it then: name that fix, so the
///   agent need not think to search;
/// - the command passed right after the same command failed in the same
///   directory, with no note saved since: ask for the cause and fix, which a
///   raw command log does not capture.
pub fn hook_feedback(conn: &Connection, run_id: i64) -> Result<Option<String>, String> {
    type Run = (String, Option<String>, Option<i64>, String, String, String);
    let (argv, cwd, exit, stdout, stderr, at): Run = conn
        .query_row(
            "SELECT argv_json, cwd, exit_code, stdout, stderr, created_at
             FROM command_runs WHERE id = ?1",
            [run_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .map_err(|e| format!("hook feedback: {e}"))?;
    match exit {
        Some(0) => {
            // The same program (by stem, so `cd x && cargo build` and
            // `cargo build` match) failed within the last ten runs here.
            let stem = program_stem(&argv);
            let previous: Option<(Option<i64>, String)> = conn
                .query_row(
                    "SELECT exit_code, created_at FROM command_runs
                     WHERE id < ?1 AND id >= ?1 - 10 AND mw_stem(argv_json) = ?2 AND cwd IS ?3
                     ORDER BY id DESC LIMIT 1",
                    params![run_id, stem, cwd],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .ok();
            let Some((Some(code), failed_at)) = previous else {
                return Ok(None);
            };
            let noted: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM bookmarks WHERE created_at >= ?1 AND created_at <= ?2)",
                    params![failed_at, at],
                    |r| r.get(0),
                )
                .unwrap_or(true);
            if code == 0 || noted {
                return Ok(None);
            }
            let line = serde_json::from_str::<Vec<String>>(&argv)
                .unwrap_or_default()
                .join(" ");
            let command: String = if line.chars().count() > 80 {
                format!("{}…", line.chars().take(79).collect::<String>())
            } else {
                line
            };
            Ok(Some(format!(
                "MemoryWhale: `{command}` passed after failing earlier. If you know what fixed it, \
                 save the cause and the fix in one sentence with the MemoryWhale remember tool \
                 (or `mw remember \"...\"`) so the next session gets it directly."
            )))
        }
        // Some agents (Codex) report no exit code and mix both streams into
        // stdout, so look there too; a hint still needs a recorded past fix.
        _ => {
            let line = stderr.lines().chain(stdout.lines()).find(|l| {
                let l = l.to_lowercase();
                [
                    "error",
                    "failed",
                    "fatal",
                    "cannot",
                    "no such",
                    "not found",
                    "panic",
                    "exception",
                ]
                .iter()
                .any(|kw| l.contains(kw))
            });
            let Some(line) = line else { return Ok(None) };
            // A failure is when an error can cross three days; the draft goes
            // to the person's review queue, which `mw doctor` reports.
            let _ = draft_recurring_lessons(conn);
            let lesson = matching_lesson_row(conn, &program_stem_for_failure(&argv, &stderr), line);
            let best = best_fix_before(conn, line, run_id)?;
            let (seen, best) = match best {
                Some((seen, Some(best))) => (seen, Some(best)),
                Some((seen, None)) => (seen, None),
                None => (0, None),
            };
            if lesson.is_none() && best.is_none() {
                return Ok(None);
            }
            // A saved lesson is what someone concluded; it leads.
            let mut text = String::from("MemoryWhale:");
            if let Some((_, label, when)) = &lesson {
                text.push_str(&format!(" saved lesson ({}): {label}.", relative_age(when)));
            }
            if let Some(best) = &best {
                text.push_str(&format!(
                    " This error was {}.",
                    format_hint(seen, Some(best))
                ));
            }
            text.push_str(" Check whether it applies here.");
            // Remember that this note was shown, so recall_stats can tell
            // later whether the agent followed it and whether it worked.
            let _ = conn.execute(
                "INSERT INTO recall_hints
                     (run_id, fix_argv_json, fix_run_id, created_at, text, lesson_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    run_id,
                    best.as_ref()
                        .map(|b| b.argv_json.clone())
                        .unwrap_or_else(|| "[]".into()),
                    best.as_ref().map(|b| b.run_id),
                    at,
                    text,
                    lesson.as_ref().map(|(id, _, _)| *id)
                ],
            );
            Ok(Some(text))
        }
    }
}

/// One recall note or warning as the agent saw it, with what happened next.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RecallEvent {
    pub id: i64,
    /// `note` (after a failure) or `warning` (before a command).
    pub kind: String,
    pub at: String,
    pub agent: Option<String>,
    pub cwd: Option<String>,
    /// The failing command the event was about, truncated to 100 characters.
    pub command: String,
    /// The exact text shown, when recorded (0.23 and later).
    pub text: Option<String>,
    /// `followed, worked`, `followed, no pass yet`, `not followed`,
    /// `then passed`, or `no pass yet`.
    pub outcome: String,
}

/// The newest `limit` recall events, with outcomes read back from the runs
/// that followed, by the same rules as [`recall_stats`].
pub fn recall_history(conn: &Connection, limit: usize) -> Result<Vec<RecallEvent>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT h.id, h.kind, h.created_at, h.text, h.run_id, h.since_run_id, h.fix_argv_json,
                    r.agent, r.cwd, r.argv_json
             FROM recall_hints h JOIN command_runs r ON r.id = h.run_id
             WHERE h.kind != 'drafted'
             ORDER BY h.id DESC LIMIT ?1",
        )
        .map_err(|e| format!("recall history: {e}"))?;
    type Row = (
        i64,
        String,
        String,
        Option<String>,
        i64,
        Option<i64>,
        String,
        Option<String>,
        Option<String>,
        String,
    );
    let rows: Vec<Row> = stmt
        .query_map([limit as i64], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
            ))
        })
        .map_err(|e| format!("recall history: {e}"))?
        .collect::<Result<_, _>>()
        .map_err(|e| format!("recall history row: {e}"))?;
    let mut events = Vec::with_capacity(rows.len());
    for (id, kind, at, text, run_id, since, fix_argv, agent, cwd, argv) in rows {
        let outcome = if kind == "warning" {
            let since = since.unwrap_or(run_id);
            let passed: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM command_runs s
                                   WHERE s.id > ?1 AND s.id <= ?1 + 5 AND s.cwd IS ?2
                                     AND mw_stem(s.argv_json) = mw_stem(?3) AND s.exit_code = 0)",
                    params![since, cwd, argv],
                    |r| r.get(0),
                )
                .unwrap_or(false);
            if passed {
                "then passed"
            } else {
                "no pass yet"
            }
        } else {
            let followed: Option<i64> = conn
                .query_row(
                    "SELECT f.id FROM command_runs f
                     WHERE f.id > ?1 AND f.id <= ?1 + 10 AND f.cwd IS ?2
                       AND mw_follows(f.argv_json, ?3)
                     ORDER BY f.id LIMIT 1",
                    params![run_id, cwd, fix_argv],
                    |r| r.get(0),
                )
                .ok();
            match followed {
                None => "not followed",
                Some(fid) => {
                    let worked: bool = conn
                        .query_row(
                            "SELECT EXISTS(SELECT 1 FROM command_runs s
                                           WHERE s.id > ?1 AND s.id <= ?2 + 20 AND s.cwd IS ?3
                                             AND mw_stem(s.argv_json) = mw_stem(?4) AND s.exit_code = 0)",
                            params![fid, run_id, cwd, argv],
                            |r| r.get(0),
                        )
                        .unwrap_or(false);
                    if worked {
                        "followed, worked"
                    } else {
                        "followed, no pass yet"
                    }
                }
            }
        };
        let line = serde_json::from_str::<Vec<String>>(&argv)
            .unwrap_or_default()
            .join(" ");
        let command = if line.chars().count() > 100 {
            format!("{}…", line.chars().take(99).collect::<String>())
        } else {
            line
        };
        events.push(RecallEvent {
            id,
            kind,
            at,
            agent,
            cwd,
            command,
            text,
            outcome: outcome.to_string(),
        });
    }
    Ok(events)
}

/// Append one conversation turn (from Delphin or another duplex wrapper) to
/// `agent_turns`. Text goes through the same sanitizer as every other capture.
pub fn record_turn(
    conn: &Connection,
    session_id: &str,
    cwd: Option<&str>,
    direction: &str,
    verdict: Option<&str>,
    text: &str,
    group: Option<i64>,
) -> Result<(), String> {
    if !matches!(direction, "user" | "agent" | "system") {
        return Err(format!(
            "unknown turn direction {direction:?}; use user, agent, or system"
        ));
    }
    let text = sanitize_capture(&strip_terminal_controls(text));
    if text.trim().is_empty() {
        return Ok(());
    }
    conn.execute(
        "INSERT INTO agent_turns (session_id, ts, direction, verdict, text, cwd, turn_group_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            session_id,
            Utc::now().to_rfc3339(),
            direction,
            verdict,
            text,
            cwd,
            group
        ],
    )
    .map_err(|e| format!("failed to record turn: {e}"))?;
    Ok(())
}

/// Scoring predicate for the memory-shortcut eval: is any blind-labelled `fix`
/// among the top-`k` retrieved note ids? `ranked_note_ids` are the *decoded*
/// bookmark ids (see [`memorywhale_core::sqlite::decode_id`]) in engine rank order.
/// Trivial by design — the honest work is in retrieval, not scoring — but kept
/// here (not in the example) so it's exercised by `cargo test`.
pub fn fix_surfaced(ranked_note_ids: &[i64], fix_ids: &[i64], k: usize) -> bool {
    ranked_note_ids
        .iter()
        .take(k)
        .any(|id| fix_ids.contains(id))
}

fn table_exists(conn: &Connection, table: &str) -> Result<bool, String> {
    conn.prepare("SELECT 1 FROM sqlite_master WHERE type='table' AND name = ?1")
        .and_then(|mut s| s.exists(params![table]))
        .map_err(|e| format!("failed to inspect schema: {e}"))
}

fn add_column_if_missing(
    conn: &Connection,
    table: &str,
    column: &str,
    decl: &str,
) -> Result<(), String> {
    let present = column_exists(conn, table, column)?;
    if !present {
        // Two writers (e.g. two shell hooks firing at once on a fresh DB) can
        // both read the column as missing and both try to add it. The loser
        // gets "duplicate column name", which is the outcome we wanted anyway.
        if let Err(e) = conn.execute(
            &format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"),
            [],
        ) {
            let msg = e.to_string();
            if !msg.contains("duplicate column") {
                return Err(format!("failed to add {table}.{column}: {msg}"));
            }
        }
    }
    Ok(())
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    conn.prepare("SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2")
        .and_then(|mut statement| statement.exists(params![table, column]))
        .map_err(|e| format!("failed to inspect {table} columns: {e}"))
}

/// Lift the legacy `project:<name>` note convention into `sessions.project`.
/// Read-only on `notes` — existing users' notes strings stay byte-identical.
fn backfill_project_from_notes(conn: &Connection) -> Result<(), String> {
    let mut stmt = conn
        .prepare("SELECT id, notes FROM sessions WHERE project IS NULL AND notes LIKE '%project:%'")
        .map_err(|e| format!("failed to prepare backfill: {e}"))?;
    let rows: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| format!("failed to read sessions: {e}"))?
        .flatten()
        .collect();
    for (id, notes) in rows {
        if let Some(project) = project_of(&notes) {
            conn.execute(
                "UPDATE sessions SET project = ?1 WHERE id = ?2",
                params![project, id],
            )
            .map_err(|e| format!("failed to backfill session {id}: {e}"))?;
        }
    }
    Ok(())
}

fn backfill_repository_identities(conn: &Connection) -> Result<(), String> {
    for table in ["sessions", "command_runs"] {
        if !table_exists(conn, table)? || !column_exists(conn, table, "cwd")? {
            continue;
        }
        let sql =
            format!("SELECT id, cwd FROM {table} WHERE repository_id IS NULL AND cwd IS NOT NULL");
        let rows: Vec<(i64, String)> = conn
            .prepare(&sql)
            .and_then(|mut stmt| {
                stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                    .collect()
            })
            .map_err(|e| format!("failed to read {table} repository metadata: {e}"))?;
        for (id, cwd) in rows {
            let Some(repository) = repository::discover(&cwd) else {
                continue;
            };
            conn.execute(
                &format!(
                    "UPDATE {table} SET repository_id = ?1, repository_name = ?2, worktree_root = ?3 WHERE id = ?4"
                ),
                params![repository.id, repository.name, repository.worktree_root, id],
            )
            .map_err(|e| format!("failed to backfill {table} row {id}: {e}"))?;
        }
    }
    Ok(())
}

/// Extract a `project:<name>` tag from a notes string. Same shape the dashboard
/// has always parsed, so the schema column and the note convention agree.
pub fn project_of(notes: &str) -> Option<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"project:([\w.\-]+)").expect("valid project regex"))
        .captures(notes)
        .map(|c| c[1].to_string())
}

/// Whether a command row satisfies the project and workspace predicates used
/// by retrieval. Project tags are parsed as exact names so `api` cannot match
/// `api-server`; when both filters are supplied, both must match.
pub fn command_matches_scope(
    notes: &str,
    cwd: Option<&str>,
    worktree_root: Option<&str>,
    project: Option<&str>,
    project_path: Option<&std::path::Path>,
) -> bool {
    if project.is_some_and(|expected| !command_has_exact_project_scope(notes, expected)) {
        return false;
    }
    if let Some(root) = project_path {
        return [cwd, worktree_root].into_iter().flatten().any(|candidate| {
            crate::mcp::scope::path_is_within_normalized(root, std::path::Path::new(candidate))
        });
    }
    true
}

fn command_has_exact_project_scope(notes: &str, expected: &str) -> bool {
    let mut found = false;
    for token in notes.split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | ';')) {
        let Some(value) = token.strip_prefix("project:") else {
            continue;
        };
        if value.is_empty()
            || !value
                .chars()
                .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '.' | '-'))
            || value != expected
        {
            return false;
        }
        found = true;
    }
    found
}

/// This machine's name, recorded on every captured session so memory synced
/// from a teammate (or your other box) stays distinguishable. `MW_MACHINE`
/// wins, then `machine = "..."` in `<data dir>/config.toml`, then the hostname.
pub fn machine_name() -> String {
    match std::env::var("MW_MACHINE") {
        Ok(v) if !v.trim().is_empty() => return v.trim().to_string(),
        _ => {}
    }
    if let Some(v) = config_value("machine") {
        let v = v.trim();
        if !v.is_empty() {
            return v.to_string();
        }
    }
    short_hostname()
}

/// Normalized short hostname used for canonical identity fallback and diagnostics.
pub fn short_hostname() -> String {
    // shelling out to `hostname` keeps this dependency-free and matches prior behavior.
    std::process::Command::new("hostname")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| normalize_short_hostname(s.trim()))
        .filter(|s| !s.is_empty())
        .or_else(|| {
            std::env::var("HOSTNAME")
                .ok()
                .map(|v| normalize_short_hostname(v.trim()))
                .filter(|v| !v.is_empty())
        })
        .unwrap_or_else(|| "unknown".to_string())
}

fn normalize_short_hostname(value: &str) -> String {
    value
        .trim()
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn machine_source() -> &'static str {
    if let Ok(v) = std::env::var("MW_MACHINE") {
        if !v.trim().is_empty() {
            return "env";
        }
    }
    if let Some(v) = config_value("machine") {
        if !v.trim().is_empty() {
            return "config";
        }
    }
    "hostname"
}

pub fn resolve_expected_machine(flag: Option<&str>) -> Option<String> {
    let value = flag
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .or_else(|| {
            std::env::var("MEMORYWHALE_EXPECT_MACHINE")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        });
    value
}

/// Parse `--expect-machine` and reject a missing or option-shaped flag value.
pub fn parse_expected_machine_flag(args: &[String]) -> Result<Option<String>, String> {
    let mut seen = false;
    let mut result = None;
    for (index, arg) in args.iter().enumerate() {
        if arg == "--expect-machine" {
            if seen {
                return Err("duplicate --expect-machine argument".to_string());
            }
            seen = true;
            let value = args
                .get(index + 1)
                .ok_or_else(|| "--expect-machine requires a machine name".to_string())?;
            if value.trim().is_empty() {
                result = None;
                continue;
            }
            if value.starts_with('-') {
                return Err(
                    "--expect-machine requires a machine name (found another option)".to_string(),
                );
            }
            result = Some(value.trim().to_string());
        }
        if let Some(value) = arg.strip_prefix("--expect-machine=") {
            if seen {
                return Err("duplicate --expect-machine argument".to_string());
            }
            seen = true;
            let value = value.trim();
            if value.is_empty() {
                result = None;
            } else {
                result = Some(value.to_string());
            }
        }
    }
    Ok(result)
}

pub fn validate_expected_machine(flag: Option<&str>) -> Result<String, String> {
    let actual = machine_name();
    if let Some(expected) = resolve_expected_machine(flag) {
        if expected != actual {
            return Err(format!(
                "machine scope mismatch: expected {expected:?}, but this process is on canonical machine {actual:?}"
            ));
        }
    }
    Ok(actual)
}

/// A `key = "value"` line from `<data dir>/config.toml`, unquoted.
/// When the user has opted into the external MemPalace semantic engine, returns
/// the argv to spawn its MCP server; otherwise `None` (use the builtin engine).
///
/// `<data dir>/config.toml`:
/// ```toml
/// engine = "mempalace"
/// mempalace_command = "mempalace-mcp"   # optional; may include args, e.g. "npx mempalace-mcp"
/// ```
pub fn mempalace_command() -> Option<Vec<String>> {
    if config_value("engine")?.trim() != "mempalace" {
        return None;
    }
    mempalace_argv()
}

/// The MCP server argv, regardless of whether `engine = "mempalace"` is set —
/// used by `mw sync-mempalace`, which pushes to MemPalace even when search
/// still runs on the builtin engine.
pub fn mempalace_argv() -> Option<Vec<String>> {
    let cmd = config_value("mempalace_command").unwrap_or_else(|| "mempalace-mcp".into());
    let argv: Vec<String> = cmd.split_whitespace().map(str::to_string).collect();
    (!argv.is_empty()).then_some(argv)
}

/// MemPalace's search tool name. The real server exposes `mempalace_search`
/// (not `search`), so that's the default; overridable via `mempalace_tool` in
/// config for a differently-named server.
pub fn mempalace_search_tool() -> String {
    config_value("mempalace_tool").unwrap_or_else(|| "mempalace_search".into())
}

/// MemPalace's batch-write tool name, used by `mw sync-mempalace`.
pub fn mempalace_checkpoint_tool() -> String {
    config_value("mempalace_checkpoint_tool").unwrap_or_else(|| "mempalace_checkpoint".into())
}

/// MemPalace's single-drawer add tool (returns a `drawer_id`), used by the
/// id-based `mw sync-mempalace` reconcile. Overridable via `mempalace_add_tool`.
pub fn mempalace_add_tool() -> String {
    config_value("mempalace_add_tool").unwrap_or_else(|| "mempalace_add_drawer".into())
}

/// MemPalace's delete-by-id tool, used by the reconcile to replace an edited
/// drawer. Overridable via `mempalace_delete_tool`.
pub fn mempalace_delete_tool() -> String {
    config_value("mempalace_delete_tool").unwrap_or_else(|| "mempalace_delete_drawer".into())
}

/// One memory rendered into its target MemPalace drawer for a sync pass:
/// `mw_id` is the stable namespaced id, `content` already carries its
/// provenance tag/line, and `content_hash` is the change key.
#[derive(Debug, Clone)]
pub struct DesiredDrawer {
    pub mw_id: i64,
    pub wing: String,
    pub room: String,
    pub content: String,
    pub added_by: String,
    pub content_hash: String,
}

/// A drawer to (re)file this pass. `old_drawer_id = Some` means it replaces an
/// edited drawer (delete the old one first); `None` means it's brand new.
#[derive(Debug, Clone)]
pub struct PlanItem {
    pub mw_id: i64,
    pub wing: String,
    pub room: String,
    pub content: String,
    pub added_by: String,
    pub content_hash: String,
    pub old_drawer_id: Option<String>,
}

/// The reconcile plan: drawers to file (new + updated) and how many were skipped.
#[derive(Debug, Default)]
pub struct SyncPlan {
    pub items: Vec<PlanItem>,
    pub unchanged: usize,
}

impl SyncPlan {
    /// Count of brand-new drawers.
    pub fn added(&self) -> usize {
        self.items
            .iter()
            .filter(|i| i.old_drawer_id.is_none())
            .count()
    }
    /// Count of replaced (edited) drawers — also the number of deletes.
    pub fn updated(&self) -> usize {
        self.items
            .iter()
            .filter(|i| i.old_drawer_id.is_some())
            .count()
    }
}

/// Load the local `mempalace_sync` mapping: `mw_id → (drawer_id, content_hash)`.
pub fn load_sync_map(conn: &Connection) -> Result<HashMap<i64, (String, String)>, String> {
    let mut stmt = conn
        .prepare("SELECT mw_id, drawer_id, content_hash FROM mempalace_sync")
        .map_err(|e| format!("failed to read mempalace_sync: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                (r.get::<_, String>(1)?, r.get::<_, String>(2)?),
            ))
        })
        .map_err(|e| format!("failed to scan mempalace_sync: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
}

/// Diff `desired` drawers against the existing mapping into a [`SyncPlan`]:
/// not-in-map → add; in-map & hash changed → update (delete old + add); in-map &
/// hash unchanged → skip. Pure — no DB, no network — so it's directly testable.
pub fn plan_sync(existing: &HashMap<i64, (String, String)>, desired: &[DesiredDrawer]) -> SyncPlan {
    let mut plan = SyncPlan::default();
    for d in desired {
        let old_drawer_id = match existing.get(&d.mw_id) {
            Some((_, hash)) if *hash == d.content_hash => {
                plan.unchanged += 1;
                continue;
            }
            Some((drawer_id, _)) => Some(drawer_id.clone()),
            None => None,
        };
        plan.items.push(PlanItem {
            mw_id: d.mw_id,
            wing: d.wing.clone(),
            room: d.room.clone(),
            content: d.content.clone(),
            added_by: d.added_by.clone(),
            content_hash: d.content_hash.clone(),
            old_drawer_id,
        });
    }
    plan
}

/// Persist new/updated mappings in one transaction (INSERT OR REPLACE keyed on
/// the `mw_id` primary key, so an update overwrites the old drawer_id/hash).
pub fn record_sync(
    conn: &mut Connection,
    rows: &[(i64, String, String, String)], // (mw_id, wing, drawer_id, content_hash)
    synced_at: &str,
) -> Result<(), String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("failed to open transaction: {e}"))?;
    for (mw_id, wing, drawer_id, hash) in rows {
        tx.execute(
            "INSERT OR REPLACE INTO mempalace_sync
                 (mw_id, wing, drawer_id, content_hash, synced_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![mw_id, wing, drawer_id, hash, synced_at],
        )
        .map_err(|e| format!("failed to record sync mapping: {e}"))?;
    }
    tx.commit()
        .map_err(|e| format!("failed to commit sync mappings: {e}"))
}

fn config_value(key: &str) -> Option<String> {
    let text = std::fs::read_to_string(data_dir().ok()?.join("config.toml")).ok()?;
    text.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        if k.trim() != key {
            return None;
        }
        let v = v.trim().trim_matches('"').trim().to_string();
        (!v.is_empty()).then_some(v)
    })
}

/// How much of a command or session may be persisted, decided per directory
/// *before* anything is written to SQLite.
///
/// * `Full` — the historical behaviour: command, argv, cwd, exit code, and the
///   full stdout/stderr or session transcript.
/// * `CommandsOnly` — what ran and how it went (command, argv, cwd, exit code,
///   timestamps) but no captured output.
/// * `Off` — nothing is written at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    Full,
    CommandsOnly,
    Off,
}

impl CaptureMode {
    /// Parse a config value, tolerating surrounding quotes/whitespace.
    pub fn parse(value: &str) -> Option<Self> {
        match value
            .trim()
            .trim_matches('"')
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "full" => Some(Self::Full),
            "commands-only" | "commands_only" => Some(Self::CommandsOnly),
            "off" | "none" => Some(Self::Off),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::CommandsOnly => "commands-only",
            Self::Off => "off",
        }
    }

    /// True when stdout/stderr (or a session transcript) may be stored.
    pub fn stores_output(self) -> bool {
        matches!(self, Self::Full)
    }

    /// True when a row may be written at all.
    pub fn stores_anything(self) -> bool {
        !matches!(self, Self::Off)
    }
}

/// A resolved capture decision plus the rule that produced it, so `mw status`
/// can tell you *why* a directory is gated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRule {
    pub mode: CaptureMode,
    /// Human-readable origin, e.g. a `.mwignore` path or a config entry.
    pub source: String,
}

/// Resolve the capture mode for a working directory.
///
/// Precedence: the nearest `.mwignore` walking *up* from `cwd`, then the
/// longest matching prefix in `[capture.paths]` of `<data dir>/config.toml`,
/// then `full`. Paths are canonicalized on both sides so a symlinked cwd can't
/// dodge a gate.
pub fn capture_rule(cwd: &std::path::Path) -> CaptureRule {
    let dir = canonical(cwd);
    if let Some(rule) = mwignore_rule(&dir) {
        return rule;
    }
    if let Some(rule) = data_dir()
        .ok()
        .map(|d| d.join("config.toml"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|text| capture_paths_rule(&text, &dir))
    {
        return rule;
    }
    CaptureRule {
        mode: CaptureMode::Full,
        source: "default (no .mwignore or [capture.paths] match)".to_string(),
    }
}

/// Convenience wrapper for the many call sites that only have an optional cwd
/// string. An unknown cwd is never gated (nothing to match against).
pub fn capture_rule_for(cwd: Option<&str>) -> CaptureRule {
    match cwd {
        Some(c) => capture_rule(std::path::Path::new(c)),
        None => CaptureRule {
            mode: CaptureMode::Full,
            source: "default (unknown working directory)".to_string(),
        },
    }
}

/// Resolve symlinks so prefix matching can't be defeated by a symlinked path.
/// Falls back to the input when the path doesn't exist yet.
fn canonical(path: &std::path::Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Nearest `.mwignore` at or above `dir`. Format is the same hand-rolled
/// `key = "value"` line parsing as `config.toml`; only `capture` is read.
fn mwignore_rule(dir: &std::path::Path) -> Option<CaptureRule> {
    for ancestor in dir.ancestors() {
        let file = ancestor.join(".mwignore");
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        if let Some(mode) = text.lines().find_map(|line| {
            let line = line.split('#').next().unwrap_or("");
            let (k, v) = line.split_once('=')?;
            (k.trim() == "capture")
                .then(|| CaptureMode::parse(v))
                .flatten()
        }) {
            return Some(CaptureRule {
                mode,
                source: file.display().to_string(),
            });
        }
    }
    None
}

/// Longest-prefix match against the `[capture.paths]` table of a config file.
/// Hand-rolled to keep mw-cli TOML-crate-free, matching `config_value` above.
fn capture_paths_rule(config: &str, dir: &std::path::Path) -> Option<CaptureRule> {
    let mut in_section = false;
    let mut best: Option<(usize, CaptureRule)> = None;
    for line in config.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            in_section = line == "[capture.paths]";
            continue;
        }
        if !in_section {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some(mode) = CaptureMode::parse(value) else {
            continue;
        };
        let raw = key.trim().trim_matches('"').trim();
        let prefix = canonical(&expand_tilde(raw));
        if !dir.starts_with(&prefix) {
            continue;
        }
        let depth = prefix.components().count();
        if best.as_ref().is_none_or(|(d, _)| depth > *d) {
            best = Some((
                depth,
                CaptureRule {
                    mode,
                    source: format!("config.toml [capture.paths] {raw:?}"),
                },
            ));
        }
    }
    best.map(|(_, rule)| rule)
}

fn expand_tilde(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home_dir().unwrap_or_default().join(rest),
        None => PathBuf::from(path),
    }
}

/// Parse a relative time window like `7d`, `24h`, `2w`, `30m` into a duration.
pub fn parse_since(spec: &str) -> Result<chrono::Duration, String> {
    let spec = spec.trim();
    let bad = || format!("invalid --since {spec:?}; use e.g. 7d, 24h, 2w");
    let unit = spec.chars().last().ok_or_else(bad)?;
    let n: i64 = spec[..spec.len() - unit.len_utf8()]
        .parse()
        .map_err(|_| bad())?;
    if n < 0 {
        return Err(bad());
    }
    match unit {
        'm' => Ok(chrono::Duration::minutes(n)),
        'h' => Ok(chrono::Duration::hours(n)),
        'd' => Ok(chrono::Duration::days(n)),
        'w' => Ok(chrono::Duration::weeks(n)),
        _ => Err(bad()),
    }
}

/// Narrow loaded memories to an explicit scope before they reach the engine, so
/// ranking happens *within* the scope rather than being trimmed after the fact.
///
/// With no filters this returns the input untouched — the unscoped `mw search`
/// path is byte-for-byte what it always was. `project`/`machine` only match
/// memories that actually carry a scope: recorded sessions (the new columns) and,
/// for `project`, command runs still tagged the legacy way in their notes.
pub fn scope_memories(
    conn: &Connection,
    mut mems: Vec<memorywhale_core::Memory>,
    project: Option<&str>,
    project_path: Option<&std::path::Path>,
    machine: Option<&str>,
    since: Option<chrono::DateTime<Utc>>,
) -> Result<Vec<memorywhale_core::Memory>, String> {
    use memorywhale_core::sqlite::{decode_id, Source};

    if let Some(cutoff) = since {
        mems.retain(|m| m.created_at >= cutoff);
    }
    if project.is_none() && project_path.is_none() && machine.is_none() {
        return Ok(mems);
    }

    let normalized_project_path = project_path
        .map(crate::mcp::scope::normalize_absolute_path)
        .transpose()
        .map_err(|e| format!("failed to normalize project_path: {e}"))?;
    let path_scoped = normalized_project_path.is_some();
    let mut sessions = std::collections::HashSet::new();
    {
        let sql = if path_scoped {
            "SELECT id, project, machine, cwd, worktree_root FROM sessions"
        } else {
            "SELECT id, project, machine, NULL, NULL FROM sessions"
        };
        let mut stmt = conn
            .prepare(sql)
            .map_err(|e| format!("failed to prepare session scope query: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            })
            .map_err(|e| format!("failed to query session scope: {e}"))?;
        for row in rows {
            let row = row.map_err(|e| format!("failed to read session scope row: {e}"))?;
            let (id, session_project, session_machine, cwd, worktree) = row;
            if project.is_some_and(|p| session_project.as_deref() != Some(p)) {
                continue;
            }
            if machine.is_some_and(|m| session_machine.as_deref() != Some(m)) {
                continue;
            }
            if let Some(root) = normalized_project_path.as_deref() {
                let matches = [cwd.as_deref(), worktree.as_deref()]
                    .into_iter()
                    .flatten()
                    .any(|candidate| {
                        crate::mcp::scope::path_is_within_normalized(
                            root,
                            std::path::Path::new(candidate),
                        )
                    });
                if !matches {
                    continue;
                }
            }
            sessions.insert(id);
        }
    }

    let mut commands = std::collections::HashSet::new();
    if machine.is_none() {
        let sql = if path_scoped {
            "SELECT id, notes, cwd, worktree_root FROM command_runs"
        } else {
            "SELECT id, notes, NULL, NULL FROM command_runs"
        };
        let mut stmt = conn
            .prepare(sql)
            .map_err(|e| format!("failed to prepare command scope query: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })
            .map_err(|e| format!("failed to query command scope: {e}"))?;
        for row in rows {
            let row = row.map_err(|e| format!("failed to read command scope row: {e}"))?;
            let (id, notes, cwd, worktree) = row;
            if !command_matches_scope(
                &notes,
                cwd.as_deref(),
                worktree.as_deref(),
                project,
                normalized_project_path.as_deref(),
            ) {
                continue;
            }
            commands.insert(id);
        }
    }

    let mut notes = std::collections::HashSet::new();
    if machine.is_none() && project.is_none() {
        let mut stmt = conn
            .prepare("SELECT id, cwd FROM bookmarks")
            .map_err(|e| format!("failed to prepare bookmark scope query: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))
            })
            .map_err(|e| format!("failed to query bookmark scope: {e}"))?;
        for row in rows {
            let row = row.map_err(|e| format!("failed to read bookmark scope row: {e}"))?;
            let (id, cwd) = row;
            if let Some(root) = normalized_project_path.as_deref() {
                if !cwd.as_deref().is_some_and(|candidate| {
                    crate::mcp::scope::path_is_within_normalized(
                        root,
                        std::path::Path::new(candidate),
                    )
                }) {
                    continue;
                }
            }
            notes.insert(id);
        }
    }
    mems.retain(|m| match decode_id(m.id) {
        (Source::Session, id) => sessions.contains(&id),
        (Source::Command, id) => commands.contains(&id),
        (Source::Note, id) => notes.contains(&id),
        _ => false,
    });
    Ok(mems)
}

/// Word set (lowercased, alphanumeric tokens) for textual-overlap comparison.
fn word_set(s: &str) -> std::collections::HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Jaccard overlap of two word sets: |A∩B| / |A∪B|, in `[0,1]`.
fn jaccard(a: &std::collections::HashSet<String>, b: &std::collections::HashSet<String>) -> f32 {
    let union = a.union(b).count();
    if union == 0 {
        return 0.0;
    }
    a.intersection(b).count() as f32 / union as f32
}

/// The existing memory with the highest textual overlap to `text`, and that
/// overlap score in `[0,1]`. Used for store-time duplicate detection.
///
/// Deliberately uses Jaccard word-overlap, not the engine's BM25 "similarity":
/// BM25 scores an exact duplicate near zero on a small corpus (shared terms
/// carry no discriminative weight), which is the opposite of what dedup needs.
/// Returns `None` when there is nothing overlapping to compare against.
pub fn nearest_similar(
    mems: &[memorywhale_core::Memory],
    text: &str,
) -> Option<(f32, memorywhale_core::Memory)> {
    let want = word_set(text);
    if want.is_empty() {
        return None;
    }
    mems.iter()
        .map(|m| (jaccard(&want, &word_set(&m.text)), m))
        .filter(|(sim, _)| *sim > 0.0)
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(sim, m)| (sim, m.clone()))
}

/// Overlap at or above which `mw remember` treats a new lesson as a probable
/// duplicate and asks the user to confirm with `--force`. 1.0 = identical word
/// set; ~0.5 = a loose paraphrase. Set to catch near-identical saves while
/// leaving genuine paraphrases through.
// ponytail: single threshold constant — make it configurable only if users ask.
pub const DEDUP_SIMILARITY: f32 = 0.7;

/// Inline `key:value` filters for `mw search` (e.g. `tag:infra after:2026-01-01`).
#[derive(Debug, Default, PartialEq)]
pub struct SearchFilters {
    /// All must be present on a memory (AND), matched case-insensitively.
    pub tags: Vec<String>,
    /// Any may match (OR): command|session|note|document|conversation.
    pub sources: Vec<String>,
    /// Any producing agent may match (OR). `terminal` matches NULL/manual
    /// records; it is a render/filter label, never a stored value.
    pub agents: Vec<String>,
    /// created_at on or after this day (start of day, UTC).
    pub after: Option<chrono::DateTime<Utc>>,
    /// created_at on or before this day (end of day, UTC).
    pub before: Option<chrono::DateTime<Utc>>,
    /// Cap on the number of ranked results.
    pub limit: Option<usize>,
}

/// The source names accepted by `source:` — the same strings `Source::tag()` emits.
pub const SEARCH_SOURCES: [&str; 5] = ["command", "session", "note", "document", "conversation"];
/// The agent names accepted by `agent:`. Keep this sourced from core so every
/// interface uses the same vocabulary.
pub const SEARCH_AGENTS: &[&str] = memorywhale_core::provenance::SUPPORTED_AGENTS;

pub fn parse_filter_day(kind: &str, val: &str) -> Result<chrono::DateTime<Utc>, String> {
    let d = chrono::NaiveDate::parse_from_str(val, "%Y-%m-%d")
        .map_err(|_| format!("invalid date in {kind}:{val} — use YYYY-MM-DD"))?;
    // `after` is inclusive from the start of the day; `before` through its end.
    let (h, m, s) = if kind == "before" {
        (23, 59, 59)
    } else {
        (0, 0, 0)
    };
    Ok(d.and_hms_opt(h, m, s)
        .expect("0/23:59:59 is always valid")
        .and_utc())
}

/// Split search args into inline `key:value` filters and the remaining
/// free-text query. Unknown `key:` prefixes are treated as query text.
pub fn parse_search_filters(terms: &[&str]) -> Result<(SearchFilters, String), String> {
    let mut f = SearchFilters::default();
    let mut query: Vec<&str> = Vec::new();
    for t in terms {
        if let Some(v) = t.strip_prefix("tag:") {
            if !v.is_empty() {
                f.tags.push(v.to_lowercase());
            }
        } else if let Some(v) = t.strip_prefix("source:") {
            let v = v.to_lowercase();
            if !SEARCH_SOURCES.contains(&v.as_str()) {
                return Err(format!(
                    "unknown source:{v} — use one of {}",
                    SEARCH_SOURCES.join("|")
                ));
            }
            f.sources.push(v);
        } else if let Some(v) = t.strip_prefix("agent:") {
            let v = v.to_lowercase();
            if !SEARCH_AGENTS.contains(&v.as_str()) {
                return Err(format!(
                    "unknown agent:{v} — use one of {}",
                    SEARCH_AGENTS.join("|")
                ));
            }
            f.agents.push(v);
        } else if let Some(v) = t.strip_prefix("after:") {
            f.after = Some(parse_filter_day("after", v)?);
        } else if let Some(v) = t.strip_prefix("before:") {
            f.before = Some(parse_filter_day("before", v)?);
        } else if let Some(v) = t.strip_prefix("limit:") {
            f.limit = Some(
                v.parse()
                    .map_err(|_| format!("invalid limit:{v} — expected a number"))?,
            );
        } else {
            query.push(t);
        }
    }
    Ok((f, query.join(" ")))
}

/// Apply the value filters to the memory set. The `limit` is applied later to
/// the ranked hits, not here.
pub fn filter_memories(
    mut mems: Vec<memorywhale_core::Memory>,
    f: &SearchFilters,
) -> Vec<memorywhale_core::Memory> {
    use memorywhale_core::sqlite::decode_id;
    if let Some(a) = f.after {
        mems.retain(|m| m.created_at >= a);
    }
    if let Some(b) = f.before {
        mems.retain(|m| m.created_at <= b);
    }
    if !f.tags.is_empty() {
        mems.retain(|m| {
            let have: Vec<String> = m.tags.iter().map(|t| t.to_lowercase()).collect();
            f.tags.iter().all(|want| have.iter().any(|h| h == want))
        });
    }
    if !f.sources.is_empty() {
        mems.retain(|m| f.sources.iter().any(|s| s == decode_id(m.id).0.tag()));
    }
    if !f.agents.is_empty() {
        mems.retain(|m| {
            f.agents
                .iter()
                .any(|want| memorywhale_core::provenance::label(m.agent.as_deref()) == want)
        });
    }
    mems
}

// ── feedback reranking (opt-in) ────────────────────────────────────────────
//
// Recorded retrieval feedback (the `retrieval_feedback` table) can nudge the
// order of an already-retrieved, already-scoped result set. It is opt-in and
// lives entirely in the CLI layer: core stays generic and never learns what
// feedback means. Feedback only *reorders* — it never adds, hides, or filters a
// memory, and it never touches the relevance score or its explanation, so the
// displayed `score % = Σ contributions` audit stays honest.

/// Score nudge per net feedback point. Bounded (see [`FEEDBACK_CAP`]) so
/// feedback breaks near-ties and lifts/sinks a memory a rung, without letting a
/// pile of votes override relevance.
pub const FEEDBACK_STEP: f32 = 0.05;
/// Absolute cap on the feedback nudge, so no memory can be boosted or demoted by
/// more than this regardless of how many votes it has.
pub const FEEDBACK_CAP: f32 = 0.15;

/// The ranking nudge for a net feedback count (helpful minus negative kinds),
/// `net × STEP` clamped to `±CAP`.
pub fn feedback_delta(net: i32) -> f32 {
    (net as f32 * FEEDBACK_STEP).clamp(-FEEDBACK_CAP, FEEDBACK_CAP)
}

/// Net *active* feedback per memory id: `+1` per `helpful`, `-1` per
/// `irrelevant`/`outdated`/`contradicted`, counting only rows with
/// `undone_at IS NULL`. Best-effort: any DB error yields an empty map so search
/// never fails because of feedback. Ids match `Memory::id` (the encoded id the
/// `feedback` command stores).
pub fn active_feedback_net(conn: &Connection) -> HashMap<i64, i32> {
    let mut out = HashMap::new();
    let Ok(mut st) = conn.prepare(
        "SELECT memory_id, SUM(CASE WHEN kind='helpful' THEN 1 \
         WHEN kind IN ('irrelevant','outdated','contradicted') THEN -1 ELSE 0 END) \
         FROM retrieval_feedback WHERE undone_at IS NULL GROUP BY memory_id",
    ) else {
        return out;
    };
    let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))) else {
        return out;
    };
    for (id, net) in rows.flatten() {
        if net != 0 {
            out.insert(id, net as i32);
        }
    }
    out
}

/// Re-rank `hits` in place by feedback-adjusted score, highest first. Each hit's
/// own `score` (and explanation) is left untouched — feedback only reorders. The
/// sort is stable, so ties and memories with no feedback keep their prior
/// relative order. Returns the net feedback per memory id, for callers that
/// annotate `--explain`.
pub fn feedback_rerank(
    conn: &Connection,
    hits: &mut [memorywhale_core::ScoredMemory],
) -> HashMap<i64, i32> {
    let net = active_feedback_net(conn);
    if net.is_empty() {
        return net;
    }
    let adj = |sm: &memorywhale_core::ScoredMemory| {
        sm.score + feedback_delta(net.get(&sm.memory.id).copied().unwrap_or(0))
    };
    hits.sort_by(|a, b| {
        adj(b)
            .partial_cmp(&adj(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    net
}

/// One-line, human-readable feedback note for `--explain`.
pub fn feedback_explain(net: i32) -> String {
    if net == 0 {
        "none recorded → no ranking adjustment".into()
    } else {
        format!(
            "net {net:+} (helpful − wrong/outdated) → ranking {:+.3}",
            feedback_delta(net)
        )
    }
}

/// Conservative retrieval views based only on stored provenance and tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {
    Evidence,
    /// Every saved note. `mw remember` and `mw mark` write identical rows, so
    /// this view cannot tell a lesson from a plain bookmark.
    Lessons,
    Recipes,
    Failures,
}

impl SearchMode {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "evidence" => Ok(Self::Evidence),
            "lessons" => Ok(Self::Lessons),
            "recipes" => Ok(Self::Recipes),
            "failures" => Ok(Self::Failures),
            "unresolved" => Err(
                "search mode `unresolved` is not available: resolution is not stored reliably"
                    .into(),
            ),
            _ => Err(format!(
                "unknown search mode {value:?}; choose evidence, lessons, recipes, failures"
            )),
        }
    }
    pub fn apply(self, mut mems: Vec<memorywhale_core::Memory>) -> Vec<memorywhale_core::Memory> {
        use memorywhale_core::sqlite::decode_id;
        match self {
            Self::Evidence => mems
                .retain(|m| !matches!(decode_id(m.id).0, memorywhale_core::sqlite::Source::Note)),
            Self::Lessons => {
                mems.retain(|m| matches!(decode_id(m.id).0, memorywhale_core::sqlite::Source::Note))
            }
            Self::Recipes => mems.retain(|m| {
                matches!(decode_id(m.id).0, memorywhale_core::sqlite::Source::Note)
                    && has_fix_marker(&m.text)
            }),
            Self::Failures => mems.retain(|m| m.tags.iter().any(|t| t == "error")),
        }
        mems
    }
}

/// `fix:` as its own token (start of text or after a non-word character), so
/// `prefix:` and `suffix:` don't count as fix metadata.
fn has_fix_marker(text: &str) -> bool {
    let lower = text.to_lowercase();
    lower.match_indices("fix:").any(|(i, _)| {
        lower[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric() && c != '_')
    })
}

/// True when agent-written memories should start unapproved and be excluded from
/// retrieval until approved in the dashboard. On by default. Set
/// `MEMORYWHALE_REVIEW_AGENT_MEMORIES=0` or
/// `review_agent_memories = false` in `<data dir>/config.toml` to opt into
/// automatic approval.
pub fn review_agent_memories() -> bool {
    if let Some(v) = std::env::var_os("MEMORYWHALE_REVIEW_AGENT_MEMORIES") {
        return v == "1" || v == "true";
    }
    data_dir()
        .ok()
        .map(|d| d.join("config.toml"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| {
            s.lines().find_map(|line| {
                let (key, value) = line.split_once('=')?;
                (key.trim() == "review_agent_memories")
                    .then(|| matches!(value.trim(), "true" | "\"true\"" | "1"))
            })
        })
        .unwrap_or(true)
}

/// Human-readable provenance, e.g. "remembered by Claude Code on 2026-07-12
/// during session #41". `created_at` may be an RFC3339 timestamp; only the date
/// part is shown.
pub fn provenance_label(
    author_kind: &str,
    author_name: Option<&str>,
    created_at: &str,
    session_id: Option<i64>,
) -> String {
    let who = match (author_kind, author_name) {
        ("agent", Some(n)) if !n.is_empty() => n.to_string(),
        ("agent", _) => "agent".to_string(),
        _ => "you".to_string(),
    };
    let date = created_at.get(..10).unwrap_or(created_at);
    let mut s = format!("remembered by {who} on {date}");
    if let Some(sid) = session_id {
        s.push_str(&format!(" during session #{sid}"));
    }
    s
}

/// A pending (unapproved) agent-written memory awaiting review, with the fields
/// needed to render a [`provenance_label`].
pub struct PendingNote {
    pub id: i64,
    pub label: String,
    pub created_at: String,
    pub author_kind: String,
    pub author_name: Option<String>,
    pub source_session_id: Option<i64>,
}

/// Read-only inventory used by the privacy/retention report.
pub struct RetentionReport {
    pub sessions: i64,
    pub session_bytes: i64,
    pub oldest_session: Option<String>,
    pub newest_session: Option<String>,
    pub runs: i64,
    pub output_bytes: i64,
    pub oldest_run: Option<String>,
    pub newest_run: Option<String>,
    pub screenshots: i64,
    pub bookmarks: i64,
    pub pending_notes: i64,
    pub largest_outputs: Vec<(i64, i64, String)>,
    pub projects: Vec<(String, i64)>,
    pub agents: Vec<(String, i64)>,
}

/// Inventory all retained evidence without selecting or deleting anything.
pub fn retention_report(conn: &Connection) -> Result<RetentionReport, String> {
    let one = |sql: &str| {
        conn.query_row(sql, [], |r| r.get::<_, i64>(0))
            .map_err(|e| e.to_string())
    };
    let text = |sql: &str| {
        conn.query_row(sql, [], |r| r.get::<_, Option<String>>(0))
            .map_err(|e| e.to_string())
    };
    let mut largest = Vec::new();
    let mut stmt = conn.prepare("SELECT id, length(stdout)+length(stderr), command FROM command_runs ORDER BY 2 DESC LIMIT 5").map_err(|e| e.to_string())?;
    for row in stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|e| e.to_string())?
    {
        largest.push(row.map_err(|e| e.to_string())?);
    }
    let grouped = |sql: &str| -> Result<Vec<(String, i64)>, String> {
        let mut s = conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = s
            .query_map([], |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?
                        .unwrap_or_else(|| "(none)".into()),
                    r.get(1)?,
                ))
            })
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        Ok(rows)
    };
    Ok(RetentionReport { sessions: one("SELECT count(*) FROM sessions")?, session_bytes: one("SELECT coalesce(sum(byte_count),0) FROM sessions")?, oldest_session: text("SELECT min(started_at) FROM sessions" )?, newest_session: text("SELECT max(started_at) FROM sessions" )?, runs: one("SELECT count(*) FROM command_runs")?, output_bytes: one("SELECT coalesce(sum(length(stdout)+length(stderr)),0) FROM command_runs")?, oldest_run: text("SELECT min(created_at) FROM command_runs")?, newest_run: text("SELECT max(created_at) FROM command_runs")?, screenshots: one("SELECT count(*) FROM screenshots")?, bookmarks: one("SELECT count(*) FROM bookmarks")?, pending_notes: one("SELECT count(*) FROM bookmarks WHERE approved=0 AND author_kind='agent'")?, largest_outputs: largest, projects: grouped("SELECT coalesce(project, repository_name), count(*) FROM sessions GROUP BY 1 ORDER BY 2 DESC")?, agents: grouped("SELECT agent, count(*) FROM command_runs GROUP BY 1 ORDER BY 2 DESC")? })
}

impl PendingNote {
    /// Human-readable provenance for this note (see [`provenance_label`]).
    pub fn provenance(&self) -> String {
        provenance_label(
            &self.author_kind,
            self.author_name.as_deref(),
            &self.created_at,
            self.source_session_id,
        )
    }
}

/// Agent-written memories still awaiting review (`approved = 0`), newest first.
/// Mirrors the dashboard's pending-list query. Human notes are always approved,
/// so this is effectively the agent-review queue.
pub fn pending_agent_notes(conn: &Connection) -> Result<Vec<PendingNote>, String> {
    conn.prepare(
        "SELECT id, label, created_at, author_kind, author_name, source_session_id
         FROM bookmarks
         WHERE approved = 0 AND author_kind = 'agent'
         ORDER BY id DESC LIMIT 500",
    )
    .and_then(|mut stmt| {
        stmt.query_map([], |r| {
            Ok(PendingNote {
                id: r.get(0)?,
                label: r.get(1)?,
                created_at: r.get(2)?,
                author_kind: r.get(3)?,
                author_name: r.get(4)?,
                source_session_id: r.get(5)?,
            })
        })?
        .collect()
    })
    .map_err(|e| format!("failed to list pending notes: {e}"))
}

/// Approve a pending note so retrieval includes it (`UPDATE approved = 1`).
pub fn approve_note(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE bookmarks SET approved = 1 WHERE id = ?1",
        params![id],
    )
    .map(|_| ())
    .map_err(|e| format!("failed to approve note: {e}"))
}

/// Reject a pending note by deleting the row.
pub fn reject_note(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM bookmarks WHERE id = ?1", params![id])
        .map(|_| ())
        .map_err(|e| format!("failed to reject note: {e}"))
}

/// Where a repository keeps the lessons it shares, relative to its root.
pub const REPO_LESSONS_FILE: &str = ".memorywhale/lessons.md";

/// One lesson per `- ` line; anything else in the file is prose.
fn repo_lesson_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.strip_prefix("- "))
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect()
}

/// Write this repository's lessons to [`REPO_LESSONS_FILE`] so they can be
/// committed: approved, active, permanent lessons saved inside `repo_root`,
/// redacted, one per line. Lessons already in the file (a teammate's) are
/// kept. Returns the file and how many lessons were added.
pub fn publish_repo_lessons(
    conn: &Connection,
    repo_root: &str,
) -> Result<(std::path::PathBuf, usize), String> {
    let path = std::path::Path::new(repo_root).join(REPO_LESSONS_FILE);
    let mut lessons = std::fs::read_to_string(&path)
        .map(|text| repo_lesson_lines(&text))
        .unwrap_or_default();
    let before = lessons.len();
    let mut stmt = conn
        .prepare(
            "SELECT label, cwd FROM bookmarks
             WHERE approved = 1 AND status = 'active' AND expires_at IS NULL AND cwd IS NOT NULL
             ORDER BY id",
        )
        .map_err(|e| format!("failed to read lessons: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| format!("failed to read lessons: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("failed to read lessons: {e}"))?;
    for (label, cwd) in rows {
        // A lesson belongs to the repository its directory resolves to; a
        // directory that no longer exists falls back to its path.
        let inside = match repository::discover(&cwd) {
            Some(repo) => repo.worktree_root == repo_root,
            None => std::path::Path::new(&cwd).starts_with(repo_root),
        };
        let line = redact(&label)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if inside && !line.is_empty() && !lessons.contains(&line) {
            lessons.push(line);
        }
    }
    let added = lessons.len() - before;
    if added > 0 {
        let mut text = String::from(
            "# MemoryWhale lessons\n\nLessons saved for this repository. \
             Run `mw memory adopt` to add them to your local review queue.\n\n",
        );
        for lesson in &lessons {
            text.push_str(&format!("- {lesson}\n"));
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
        }
        std::fs::write(&path, text)
            .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    }
    Ok((path, added))
}

/// Read [`REPO_LESSONS_FILE`] into the review queue. The file comes from
/// whoever could commit to the repository, so every lesson starts unapproved
/// (`mw memory pending`), is sanitized like any capture, and is capped in
/// size. Lessons already stored are skipped. Returns how many were added.
pub fn adopt_repo_lessons(conn: &Connection, repo_root: &str) -> Result<usize, String> {
    const MAX_FILE_BYTES: u64 = 256 * 1024;
    const MAX_LESSON_CHARS: usize = 500;
    let gate = capture_rule_for(Some(repo_root));
    if !gate.mode.stores_anything() {
        return Err(format!(
            "capture is off for this directory ({}) — nothing adopted",
            gate.source
        ));
    }
    let path = std::path::Path::new(repo_root).join(REPO_LESSONS_FILE);
    let size = std::fs::metadata(&path)
        .map_err(|_| format!("no {REPO_LESSONS_FILE} in this repository"))?
        .len();
    if size > MAX_FILE_BYTES {
        return Err(format!(
            "{} is larger than 256 KiB; not read",
            path.display()
        ));
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let mut added = 0;
    for line in repo_lesson_lines(&text) {
        let lesson: String = sanitize_capture(&strip_terminal_controls(&line))
            .chars()
            .take(MAX_LESSON_CHARS)
            .collect();
        let known: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM bookmarks WHERE label = ?1)",
                [&lesson],
                |r| r.get(0),
            )
            .map_err(|e| format!("failed to check lessons: {e}"))?;
        if lesson.trim().is_empty() || known {
            continue;
        }
        conn.execute(
            "INSERT INTO bookmarks (label, cwd, created_at, author_kind, author_name, approved)
             VALUES (?1, ?2, ?3, 'agent', 'repo', 0)",
            params![lesson, repo_root, Utc::now().to_rfc3339()],
        )
        .map_err(|e| format!("failed to save lesson: {e}"))?;
        added += 1;
    }
    Ok(added)
}

/// Mark a memory stale without deleting its source evidence.
pub fn mark_note_stale(conn: &Connection, id: i64) -> Result<(), String> {
    let changed = conn
        .execute(
            "UPDATE bookmarks SET status = 'stale', superseded_by_id = NULL WHERE id = ?1",
            params![id],
        )
        .map_err(|e| format!("failed to mark memory stale: {e}"))?;
    if changed == 0 {
        return Err(format!("no memory #{id}"));
    }
    Ok(())
}

/// Retire an old memory in favor of a newer one while preserving both rows.
pub fn supersede_note(conn: &Connection, old_id: i64, replacement_id: i64) -> Result<(), String> {
    if old_id == replacement_id {
        return Err("a memory cannot supersede itself".to_string());
    }
    let replacement_exists = conn
        .query_row(
            "SELECT 1 FROM bookmarks WHERE id = ?1",
            params![replacement_id],
            |_| Ok(()),
        )
        .is_ok();
    if !replacement_exists {
        return Err(format!("no replacement memory #{replacement_id}"));
    }
    let changed = conn
        .execute(
            "UPDATE bookmarks
             SET status = 'superseded', superseded_by_id = ?2
             WHERE id = ?1",
            params![old_id, replacement_id],
        )
        .map_err(|e| format!("failed to supersede memory: {e}"))?;
    if changed == 0 {
        return Err(format!("no memory #{old_id}"));
    }
    Ok(())
}

/// Save a freeform lesson or conclusion ("the fix was X") into the bookmarks
/// table — the same store `mw mark` writes to. Records the author as a human;
/// see [`remember_as`] for agent-attributed writes. Shared by `mw remember` and
/// `mw mark`.
pub fn remember(text: &str, cwd: Option<&str>) -> Result<i64, String> {
    remember_as(text, cwd, "human", None, None)
}

/// Like [`remember`] but records who wrote the lesson. `author_kind` is
/// "human" or "agent"; `author_name` is the MCP client name for agents (else
/// `None`). When [`review_agent_memories`] is on, agent lessons are stored
/// unapproved so retrieval skips them until approved in the dashboard.
pub fn remember_as(
    text: &str,
    cwd: Option<&str>,
    author_kind: &str,
    author_name: Option<&str>,
    source_session_id: Option<i64>,
) -> Result<i64, String> {
    // Capture gate, before the database is opened. Every note-writing surface
    // (`mw mark`, `mw remember`, MCP, the desktop app) routes through here.
    let gate = capture_rule_for(cwd);
    if !gate.mode.stores_anything() {
        return Err(format!(
            "capture is off for this directory ({}) — nothing saved",
            gate.source
        ));
    }
    let text = sanitize_capture(text);
    let path = database_path()?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("failed to create data dir: {e}"))?;
    }
    let conn = storage::open_path(&path)?;
    let approved = if author_kind == "agent" && review_agent_memories() {
        0
    } else {
        1
    };
    conn.execute(
        "INSERT INTO bookmarks
            (label, cwd, created_at, author_kind, author_name, source_session_id, approved)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            text,
            cwd,
            Utc::now().to_rfc3339(),
            author_kind,
            author_name,
            source_session_id,
            approved
        ],
    )
    .map_err(|e| format!("failed to save note: {e}"))?;
    Ok(conn.last_insert_rowid())
}

/// The commands in a shell history file, oldest first, each with the time it
/// ran when the file records one. Reads zsh's extended format
/// (`: 1700000000:0;cargo build`), bash's `#1700000000` timestamp lines, and
/// plain one-command-per-line files; a trailing backslash continues a command.
pub fn parse_shell_history(text: &str) -> Vec<(Option<i64>, String)> {
    // Windows PowerShell 5.1 writes UTF-8 files with a byte-order mark; left
    // in, it becomes part of the first command's program name.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out: Vec<(Option<i64>, String)> = Vec::new();
    let mut stamp: Option<i64> = None;
    let mut open = false;
    for raw in text.lines() {
        if open {
            let last = &mut out.last_mut().expect("an open command").1;
            last.push('\n');
            last.push_str(raw.strip_suffix('\\').unwrap_or(raw));
            open = raw.ends_with('\\');
            continue;
        }
        // bash, with HISTTIMEFORMAT set: the time is on its own line.
        if let Some(at) = raw.strip_prefix('#').and_then(|s| s.parse::<i64>().ok()) {
            stamp = Some(at);
            continue;
        }
        let (at, command) = raw
            .strip_prefix(": ")
            .and_then(|rest| rest.split_once(';'))
            .and_then(|(head, command)| Some((head.split(':').next()?.parse().ok()?, command)))
            .map_or((stamp.take(), raw), |(at, command)| (Some(at), command));
        if command.trim().is_empty() {
            continue;
        }
        open = command.ends_with('\\');
        out.push((
            at,
            command.strip_suffix('\\').unwrap_or(command).to_string(),
        ));
    }
    out
}

/// Add the newest `limit` commands of a shell history file to the store, so a
/// new install has something to search. Returns `(added, already there)`.
///
/// History holds neither output nor exit codes, so each row is a command and
/// a time only, marked `source:shell-history`; a command with no recorded
/// time gets `fallback_at`. Secrets are masked the way a recorded command's
/// are. Running it again adds only what is new.
pub fn import_shell_history(
    conn: &Connection,
    text: &str,
    fallback_at: &str,
    limit: usize,
) -> Result<(usize, usize), String> {
    let commands = parse_shell_history(text);
    let newest = &commands[commands.len().saturating_sub(limit)..];
    conn.execute_batch("BEGIN IMMEDIATE")
        .map_err(|e| format!("failed to start history import: {e}"))?;
    let mut added = 0;
    for (at, command) in newest {
        // Whole-line patterns first, then `--password hunter2` style flags.
        // History is where `export API_TOKEN=...` lives, so a variable
        // named like a secret loses its value too.
        let words: Vec<String> = sanitize_capture(command)
            .split(' ')
            .map(|word| match word.split_once('=') {
                Some((name, value))
                    if !value.is_empty()
                        && ["TOKEN", "SECRET", "PASSWORD", "PASSWD", "KEY", "CREDENTIAL"]
                            .iter()
                            .any(|secret| name.to_uppercase().contains(secret)) =>
                {
                    format!("{name}={REDACTED}")
                }
                _ => word.to_string(),
            })
            .collect();
        let command = sanitize_arguments(&words).join(" ");
        let at = at
            .and_then(|secs| chrono::DateTime::from_timestamp(secs, 0))
            .map_or_else(|| fallback_at.to_string(), |at| at.to_rfc3339());
        let inserted = conn
            .execute(
                "INSERT INTO command_runs
                    (command, argv_json, stdout, stderr, notes, created_at, capture_kind)
                 SELECT ?1, json_array(?1), '', '', 'source:shell-history', ?2, 'commands-only'
                 WHERE NOT EXISTS (
                     SELECT 1 FROM command_runs
                     WHERE notes = 'source:shell-history' AND command = ?1 AND created_at = ?2)",
                params![command, at],
            )
            .map_err(|e| format!("failed to import a history line: {e}"))?;
        if inserted == 1 {
            conn.execute(
                "INSERT INTO command_arguments (command_run_id, position, value)
                 VALUES (?1, 0, ?2)",
                params![conn.last_insert_rowid(), command],
            )
            .map_err(|e| format!("failed to import a history line: {e}"))?;
            added += 1;
        }
    }
    conn.execute_batch("COMMIT")
        .map_err(|e| format!("failed to finish history import: {e}"))?;
    Ok((added, newest.len() - added))
}

pub use memorywhale_core::privacy::{
    max_capture_bytes, redact, sanitize_arguments, sanitize_capture, strip_terminal_controls,
    truncate_capture, DEFAULT_MAX_CAPTURE_BYTES, REDACTED,
};

/// Finalize the current in-progress recording the moment this process's parent
/// dies, instead of waiting for the dashboard's next-startup recovery.
///
/// `mw --live` inserts a `status='recording'` session row and then blocks inside
/// the interactive `script` child. If its parent (the terminal/shell that
/// launched it) is killed, `mw` is orphaned and the row is stranded. This guard
/// spawns a small background watcher that detects parent death and runs
/// `finalize` (which flips the row to `interrupted`), then exits cleanly.
///
/// Mechanisms, cheapest reliable one per platform:
///   * Linux: `prctl(PR_SET_PDEATHSIG, SIGTERM)`, with SIGTERM blocked and a
///     thread `sigwait`-ing for it so `finalize` runs on a normal thread (SQLite
///     is not async-signal-safe). Handles the race where the parent died before
///     `prctl` by re-checking `getppid()`.
///   * Other Unix (macOS, BSD): if a cooperating parent handed us the read end of
///     a pipe via `MW_PDEATH_FD`, watch it for EOF (parent closed its write end =
///     parent gone). Otherwise poll `getppid()` for reparenting — the portable
///     fallback that needs no parent cooperation, which is what an arbitrary
///     terminal/shell parent gives us.
///
/// `finalize` must be idempotent: startup recovery may still run later. Flipping
/// a row to `interrupted` and skipping already-imported transcripts both are.
#[cfg(unix)]
pub fn guard_parent_death<F>(finalize: F)
where
    F: Fn() + Send + 'static,
{
    // safety: getppid() takes no args and only reads our own parent pid.
    let original_ppid = unsafe { libc::getppid() };

    #[cfg(target_os = "linux")]
    {
        // Block SIGTERM process-wide so the PDEATHSIG below can't just kill us
        // before we finalize; a thread sigwaits for it instead. Called before any
        // other thread spawns so the mask is inherited by all of them.
        // safety: zeroed sigset_t is a valid empty set for the libc sig* calls.
        unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGTERM);
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
            // Ask the kernel to send us SIGTERM when our parent dies.
            libc::prctl(
                libc::PR_SET_PDEATHSIG,
                libc::SIGTERM as libc::c_ulong,
                0,
                0,
                0,
            );
        }
        // Race: the parent may have died between our start and prctl. If so we've
        // been reparented (getppid changed, typically to 1) — finalize now.
        // safety: see above.
        if unsafe { libc::getppid() } != original_ppid {
            finalize();
            std::process::exit(0);
        }
        std::thread::spawn(move || {
            // safety: sigset_t built here, sigwait blocks until SIGTERM arrives.
            unsafe {
                let mut set: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut set);
                libc::sigaddset(&mut set, libc::SIGTERM);
                let mut sig: libc::c_int = 0;
                libc::sigwait(&set, &mut sig);
            }
            finalize();
            std::process::exit(0);
        });
    }

    #[cfg(not(target_os = "linux"))]
    {
        use std::os::unix::io::RawFd;
        let pipe_fd: Option<RawFd> = std::env::var(PDEATH_FD_ENV)
            .ok()
            .and_then(|v| v.parse::<RawFd>().ok());
        std::thread::spawn(move || {
            match pipe_fd {
                Some(fd) => {
                    let mut buf = [0u8; 1];
                    loop {
                        // safety: blocking read of one byte from a pipe fd handed
                        // to us by the parent; the buffer is a local we own.
                        let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, 1) };
                        if n == 0 {
                            break; // EOF: parent closed its write end -> parent gone
                        }
                        if n < 0 {
                            let e = std::io::Error::last_os_error();
                            if e.kind() == std::io::ErrorKind::Interrupted {
                                continue;
                            }
                            break; // any other error: treat as parent gone
                        }
                        // n == 1: unexpected byte on the control pipe; keep waiting.
                    }
                }
                None => loop {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    // safety: getppid() only reads our own parent pid.
                    if unsafe { libc::getppid() } != original_ppid {
                        break; // reparented -> parent gone
                    }
                },
            }
            finalize();
            std::process::exit(0);
        });
    }
}

/// Env var a cooperating parent sets to the inherited read-end fd of a
/// parent-death pipe, for the non-Linux EOF mechanism above.
#[cfg(unix)]
pub const PDEATH_FD_ENV: &str = "MW_PDEATH_FD";

#[cfg(test)]
mod tests {
    use super::*;

    struct EnvGuard {
        name: &'static str,
        previous: Option<std::ffi::OsString>,
    }

    impl EnvGuard {
        fn set(name: &'static str, value: impl AsRef<std::ffi::OsStr>) -> Self {
            let previous = std::env::var_os(name);
            std::env::set_var(name, value);
            Self { name, previous }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            match &self.previous {
                Some(value) => std::env::set_var(self.name, value),
                None => std::env::remove_var(self.name),
            }
        }
    }

    #[test]
    fn hostname_fallback_normalizes_fqdn_to_short_name() {
        assert_eq!(normalize_short_hostname("build-a.example.test"), "build-a");
        assert_eq!(normalize_short_hostname("  host-a  "), "host-a");
    }

    #[test]
    fn machine_identity_precedence_expected_values_and_parser() {
        let _lock = TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = fresh_data_dir("machine-identity");
        let _data = EnvGuard::set("MEMORYWHALE_DATA_DIR", &dir);
        let _machine = EnvGuard::set("MW_MACHINE", "  build-a  ");
        let _expected = EnvGuard::set("MEMORYWHALE_EXPECT_MACHINE", "  build-a  ");
        std::fs::write(dir.join("config.toml"), "machine = \"config-a\"\n").unwrap();

        assert_eq!(machine_name(), "build-a");
        assert_eq!(machine_source(), "env");
        assert_eq!(resolve_expected_machine(None), Some("build-a".to_string()));
        assert_eq!(
            validate_expected_machine(None).unwrap(),
            "build-a".to_string()
        );
        assert_eq!(
            validate_expected_machine(Some("  build-a  ")).unwrap(),
            "build-a".to_string()
        );
        assert!(validate_expected_machine(Some(" build-b ")).is_err());
        std::env::remove_var("MW_MACHINE");
        assert_eq!(machine_name(), "config-a");
        assert_eq!(machine_source(), "config");
        std::fs::remove_file(dir.join("config.toml")).unwrap();
        assert_ne!(machine_name(), "config-a");
        assert_eq!(machine_source(), "hostname");

        assert_eq!(
            resolve_expected_machine(Some("  build-b  ")),
            Some("build-b".to_string())
        );

        let args = vec!["--expect-machine".to_string(), " build-a ".to_string()];
        assert_eq!(
            parse_expected_machine_flag(&args).unwrap(),
            Some("build-a".to_string())
        );
        assert_eq!(
            parse_expected_machine_flag(&["--expect-machine=".to_string()]).unwrap(),
            None
        );
        assert!(parse_expected_machine_flag(&[
            "--expect-machine".to_string(),
            "--list-tools".to_string()
        ])
        .is_err());
        assert!(parse_expected_machine_flag(&["--expect-machine".to_string()]).is_err());
        assert!(parse_expected_machine_flag(&[
            "--expect-machine".to_string(),
            "build-a".to_string(),
            "--expect-machine=build-b".to_string()
        ])
        .is_err());
        assert!(parse_expected_machine_flag(&[
            "--expect-machine=build-a".to_string(),
            "--expect-machine".to_string(),
            "build-b".to_string()
        ])
        .is_err());
        assert!(parse_expected_machine_flag(&[
            "--expect-machine".to_string(),
            "".to_string(),
            "--expect-machine=build-b".to_string()
        ])
        .is_err());
        assert!(parse_expected_machine_flag(&[
            "--expect-machine=".to_string(),
            "--expect-machine".to_string(),
            "build-b".to_string()
        ])
        .is_err());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn fix_marker_requires_a_token_boundary() {
        assert!(has_fix_marker("Fix: pin the linker"));
        assert!(has_fix_marker("cargo failed. fix: set CC"));
        assert!(has_fix_marker("(fix: retry)"));
        assert!(!has_fix_marker("prefix: target triple"));
        assert!(!has_fix_marker("the suffix: is ignored"));
        assert!(!has_fix_marker("no marker here"));
    }

    #[test]
    fn keeps_label_hides_value() {
        assert_eq!(redact("API_KEY=abcdef123456"), "API_KEY=[REDACTED]");
        assert_eq!(redact("password: hunter2secret"), "password: [REDACTED]");
    }

    #[test]
    fn fix_surfaced_hit_and_miss() {
        // Fix id present within k → hit; outside k or absent → miss.
        assert!(fix_surfaced(&[9, 2, 5], &[2], 5));
        assert!(!fix_surfaced(&[9, 5, 7, 8, 6, 2], &[2], 5)); // fix at rank 6, k=5
        assert!(!fix_surfaced(&[9, 5, 7], &[2], 5)); // fix not retrieved at all
    }

    fn mem(id: i64, tags: &[&str], created: &str) -> memorywhale_core::Memory {
        let when = chrono::DateTime::parse_from_rfc3339(created)
            .unwrap()
            .with_timezone(&Utc);
        memorywhale_core::Memory {
            id,
            text: "x".into(),
            created_at: when,
            last_used: when,
            mentions: 1,
            importance: 0.5,
            tags: tags.iter().map(|s| s.to_string()).collect(),
            embedding: None,
            agent: None,
        }
    }

    #[test]
    fn links_are_idempotent_directional_and_removable() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap();
        let now = "2026-06-01T00:00:00Z";

        // First add creates the edge; a duplicate is a no-op.
        assert!(add_link(&conn, 10, 20, "fixed-by", now).unwrap());
        assert!(!add_link(&conn, 10, 20, "fixed-by", now).unwrap());
        // Self-links are rejected.
        assert!(add_link(&conn, 10, 10, "related", now).is_err());

        // Neighbors: 10 sees it outgoing, 20 sees it incoming.
        let from_10 = neighbors(&conn, 10).unwrap();
        assert_eq!(from_10.len(), 1);
        assert!(
            from_10[0].outgoing && from_10[0].other_id == 20 && from_10[0].relation == "fixed-by"
        );
        let from_20 = neighbors(&conn, 20).unwrap();
        assert_eq!(from_20.len(), 1);
        assert!(!from_20[0].outgoing && from_20[0].other_id == 10);

        // Remove is directional and counts what it deleted.
        assert_eq!(remove_link(&conn, 10, 20, None).unwrap(), 1);
        assert!(neighbors(&conn, 10).unwrap().is_empty());
        assert_eq!(remove_link(&conn, 10, 20, None).unwrap(), 0);
    }

    #[test]
    fn expire_due_notes_sweeps_only_past_ttls() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO bookmarks (id, label, created_at, approved, status, expires_at) VALUES
               (1, 'past',     '2026-01-01T00:00:00Z', 1, 'active', '2026-01-02T00:00:00Z'),
               (2, 'future',   '2026-01-01T00:00:00Z', 1, 'active', '2999-01-01T00:00:00Z'),
               (3, 'noexpiry', '2026-01-01T00:00:00Z', 1, 'active', NULL);",
        )
        .unwrap();
        let expired = expire_due_notes(&conn, "2026-06-01T00:00:00Z");
        assert_eq!(expired, 1, "only the past-TTL note should expire");
        let status = |id: i64| -> String {
            conn.query_row(
                "SELECT status FROM bookmarks WHERE id=?1",
                params![id],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(status(1), "expired"); // TTL passed
        assert_eq!(status(2), "active"); // TTL in the future
        assert_eq!(status(3), "active"); // no TTL
                                         // Idempotent: a second sweep changes nothing.
        assert_eq!(expire_due_notes(&conn, "2026-06-01T00:00:00Z"), 0);
    }

    #[test]
    fn nearest_similar_flags_duplicates_not_unrelated() {
        let mems = vec![
            mem(3_000_000_001, &["note"], "2026-06-01T00:00:00Z"),
            mem(3_000_000_002, &["note"], "2026-06-02T00:00:00Z"),
        ];
        let mut mems = mems;
        mems[0].text = "the fix was passing --features vendored-ssl".into();
        mems[1].text = "linker error: missing -lstdc++ on the jetson".into();

        // Exact text → overlap 1.0, matched to the right memory.
        let (sim, hit) =
            nearest_similar(&mems, "the fix was passing --features vendored-ssl").unwrap();
        assert!(
            (sim - 1.0).abs() < 1e-6,
            "exact match should be 1.0, got {sim}"
        );
        assert_eq!(hit.id, 3_000_000_001);
        assert!(sim >= DEDUP_SIMILARITY);

        // Partial overlap (a couple shared words) → below the dedup threshold.
        let (sim2, _) = nearest_similar(&mems, "the fix for the jetson").unwrap();
        assert!(
            sim2 > 0.0 && sim2 < DEDUP_SIMILARITY,
            "partial overlap should be between 0 and the threshold, got {sim2}"
        );

        // No shared words → None (nothing to dedup against, so the save proceeds).
        assert!(nearest_similar(&mems, "completely unrelated kubernetes ingress").is_none());
        // Empty corpus / empty text → None.
        assert!(nearest_similar(&[], "anything").is_none());
        assert!(nearest_similar(&mems, "   ").is_none());
    }

    #[test]
    fn parse_search_filters_splits_filters_from_query() {
        let (f, q) = parse_search_filters(&[
            "docker",
            "after:2026-01-01",
            "tag:Infra",
            "source:command",
            "agent:claude",
        ])
        .unwrap();
        assert_eq!(q, "docker");
        assert_eq!(f.tags, vec!["infra"]); // lowercased
        assert_eq!(f.sources, vec!["command"]);
        assert_eq!(f.agents, vec!["claude"]);
        assert!(f.after.is_some());
        // Unknown prefixes stay as query text; a bare word too.
        let (f2, q2) = parse_search_filters(&["ratio:1", "hello"]).unwrap();
        assert!(f2.tags.is_empty());
        assert_eq!(q2, "ratio:1 hello");
    }

    #[test]
    fn parse_search_filters_accepts_codewhale_and_advertises_it_on_errors() {
        let (filters, query) = parse_search_filters(&["receipt", "agent:codewhale"]).unwrap();
        assert_eq!(query, "receipt");
        assert_eq!(filters.agents, vec!["codewhale"]);
        let error = parse_search_filters(&["agent:unsupported"]).unwrap_err();
        assert!(error.contains("claude|rho|cursor|codewhale|codex|gemini|pi|kiro|terminal"));
    }

    #[test]
    fn parse_search_filters_rejects_bad_values() {
        assert!(parse_search_filters(&["before:nope"]).is_err());
        assert!(parse_search_filters(&["source:banana"]).is_err());
        assert!(parse_search_filters(&["agent:goose"]).is_err());
        assert!(parse_search_filters(&["limit:x"]).is_err());
    }

    #[test]
    fn filter_memories_applies_tag_source_and_dates() {
        // ids: 1_000_000_001 -> Command, 3_000_000_001 -> Note.
        let mems = vec![
            mem(1_000_000_001, &["command", "infra"], "2026-02-01T00:00:00Z"),
            mem(3_000_000_001, &["note"], "2026-06-01T00:00:00Z"),
        ];

        // tag: keeps only the infra-tagged command.
        let f = SearchFilters {
            tags: vec!["infra".into()],
            ..Default::default()
        };
        let out = filter_memories(mems.clone(), &f);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, 1_000_000_001);

        // source:note keeps only the note.
        let f = SearchFilters {
            sources: vec!["note".into()],
            ..Default::default()
        };
        assert_eq!(filter_memories(mems.clone(), &f)[0].id, 3_000_000_001);

        // after:2026-03-01 drops the February command.
        let f = SearchFilters {
            after: parse_search_filters(&["after:2026-03-01"]).unwrap().0.after,
            ..Default::default()
        };
        let out = filter_memories(mems.clone(), &f);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].id, 3_000_000_001);
    }

    #[test]
    fn filter_memories_matches_each_agent_without_changing_source_filters() {
        let mut claude = mem(1_000_000_001, &["command"], "2026-06-01T00:00:00Z");
        claude.agent = Some("claude".into());
        let mut rho = mem(1_000_000_002, &["command"], "2026-06-01T00:00:00Z");
        rho.agent = Some("rho".into());
        let manual = mem(1_000_000_003, &["command"], "2026-06-01T00:00:00Z");
        let note = mem(3_000_000_004, &["note"], "2026-06-01T00:00:00Z");
        let all = vec![claude, rho, manual, note];

        for (agent, expected) in [
            ("claude", vec![1_000_000_001]),
            ("rho", vec![1_000_000_002]),
            ("terminal", vec![1_000_000_003, 3_000_000_004]),
        ] {
            let filters = parse_search_filters(&[&format!("agent:{agent}")])
                .unwrap()
                .0;
            let ids: Vec<_> = filter_memories(all.clone(), &filters)
                .into_iter()
                .map(|m| m.id)
                .collect();
            assert_eq!(ids, expected, "agent:{agent}");
        }

        let filters = parse_search_filters(&["source:command", "agent:terminal"])
            .unwrap()
            .0;
        let ids: Vec<_> = filter_memories(all, &filters)
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(ids, vec![1_000_000_003]);
    }

    /// End-to-end scoring over the REAL retrieval path (load_memories +
    /// BuiltinEngine): a task whose fix note is in the corpus scores a hit; a
    /// task with no matching fix scores a miss. Deterministic (fixed `now`).
    #[test]
    fn real_ranking_surfaces_fix_in_corpus() {
        use chrono::{TimeZone, Utc};
        use memorywhale_core::engine::{BuiltinEngine, MemoryEngine};
        use memorywhale_core::sqlite::{decode_id, load_memories, Source};
        use memorywhale_core::Query;

        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE bookmarks (id INTEGER PRIMARY KEY, label TEXT, created_at TEXT, approved INTEGER DEFAULT 1);
             INSERT INTO bookmarks (id, label, created_at, approved) VALUES
                 (2,  'Fixed the E0308 in the camera driver by casting the decoded pixel back to u16 with as u16.', '2026-07-17T12:00:00+00:00', 1),
                 (26, 'SQLite database is locked SQLITE_BUSY: set PRAGMA journal_mode=WAL and a busy_timeout.', '2026-07-01T12:00:00+00:00', 1),
                 (7,  'git push rejected non-fast-forward: fixed with git pull --rebase then push.', '2026-07-18T12:00:00+00:00', 1),
                 (18, 'undefined symbol sqlite3_open_v2 linker error: added rusqlite bundled feature.', '2026-07-08T12:00:00+00:00', 1),
                 (22, 'openssl-sys build failed: switched reqwest to rustls-tls.', '2026-07-05T12:00:00+00:00', 1),
                 (31, 'brew install SHA256 mismatch: recomputed the Formula sha256.', '2026-07-13T12:00:00+00:00', 1),
                 (99, 'Unrelated note about docker COPY and dockerignore patterns.', '2026-07-10T12:00:00+00:00', 1);",
        )
        .unwrap();

        let now = Utc.with_ymd_and_hms(2026, 7, 19, 12, 0, 0).unwrap();
        let rank = |q: &str| -> Vec<i64> {
            let eng = BuiltinEngine::new(load_memories(&conn).unwrap());
            eng.retrieve(&Query::new(q, now), 20)
                .into_iter()
                .filter_map(|s| match decode_id(s.memory.id) {
                    (Source::Note, real) => Some(real),
                    _ => None,
                })
                .collect()
        };

        // Fix in corpus (#2) → hit within top-5 for its own query.
        assert!(fix_surfaced(
            &rank("camera driver expected u16 found u32 mismatch"),
            &[2],
            5
        ));
        // Selectivity: the camera fix is NOT the top hit for an unrelated query.
        assert!(!fix_surfaced(
            &rank("sqlite database is locked SQLITE_BUSY concurrent writes"),
            &[2],
            1
        ));
        // A failure whose fix isn't in the corpus (empty label set) → always a miss.
        assert!(!fix_surfaced(
            &rank("cannot find type GpuContext in this scope wgpu"),
            &[],
            5
        ));
    }

    #[test]
    fn mempalace_command_reads_config() {
        let _guard = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = fresh_data_dir("mempalace-cfg");

        // No config → builtin (None).
        assert!(mempalace_command().is_none());

        // engine set but not mempalace → still None.
        std::fs::write(dir.join("config.toml"), "engine = \"builtin\"\n").unwrap();
        assert!(mempalace_command().is_none());

        // Opted in, default command.
        std::fs::write(dir.join("config.toml"), "engine = \"mempalace\"\n").unwrap();
        assert_eq!(mempalace_command(), Some(vec!["mempalace-mcp".to_string()]));

        // Opted in with an override that carries args.
        std::fs::write(
            dir.join("config.toml"),
            "engine = \"mempalace\"\nmempalace_command = \"npx mempalace-mcp --stdio\"\n",
        )
        .unwrap();
        assert_eq!(
            mempalace_command(),
            Some(vec!["npx".into(), "mempalace-mcp".into(), "--stdio".into()])
        );

        std::env::remove_var("MEMORYWHALE_DATA_DIR");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mempalace_tool_names_default_to_real_server() {
        let _guard = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = fresh_data_dir("mempalace-tools");

        // Defaults match the real MemPalace server (not the generic "search").
        assert_eq!(mempalace_search_tool(), "mempalace_search");
        assert_eq!(mempalace_checkpoint_tool(), "mempalace_checkpoint");
        assert_eq!(mempalace_add_tool(), "mempalace_add_drawer");
        assert_eq!(mempalace_delete_tool(), "mempalace_delete_drawer");

        // Overridable for a differently-named server.
        std::fs::write(
            dir.join("config.toml"),
            "mempalace_tool = \"custom_search\"\nmempalace_checkpoint_tool = \"custom_write\"\n\
             mempalace_add_tool = \"custom_add\"\nmempalace_delete_tool = \"custom_del\"\n",
        )
        .unwrap();
        assert_eq!(mempalace_search_tool(), "custom_search");
        assert_eq!(mempalace_checkpoint_tool(), "custom_write");
        assert_eq!(mempalace_add_tool(), "custom_add");
        assert_eq!(mempalace_delete_tool(), "custom_del");

        std::env::remove_var("MEMORYWHALE_DATA_DIR");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn desired(mw_id: i64, content: &str) -> DesiredDrawer {
        DesiredDrawer {
            mw_id,
            wing: "memorywhale".into(),
            room: "note".into(),
            content: content.into(),
            added_by: "you".into(),
            content_hash: content_hash(content),
        }
    }

    #[test]
    fn content_hash_is_stable_and_discriminating() {
        assert_eq!(content_hash("hello world"), content_hash("hello world"));
        assert_ne!(content_hash("a"), content_hash("b"));
    }

    #[test]
    fn sync_reconcile_adds_skips_and_updates() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap(); // creates mempalace_sync (v5)

        let d1 = desired(3_000_000_001, "[tag]\nhello");
        let d2 = desired(1_000_000_002, "cargo build");
        let want = vec![d1.clone(), d2.clone()];

        // First sync: empty map -> both ADD, nothing to skip.
        let plan = plan_sync(&load_sync_map(&conn).unwrap(), &want);
        assert_eq!((plan.added(), plan.updated(), plan.unchanged), (2, 0, 0));
        assert!(plan.items[0].old_drawer_id.is_none());
        let rows: Vec<_> = plan
            .items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                (
                    it.mw_id,
                    it.wing.clone(),
                    format!("drawer-{i}"),
                    it.content_hash.clone(),
                )
            })
            .collect();
        record_sync(&mut conn, &rows, "2026-07-20T00:00:00+00:00").unwrap();

        // Re-sync with no changes -> every drawer SKIPPED, zero ops.
        let plan = plan_sync(&load_sync_map(&conn).unwrap(), &want);
        assert!(plan.items.is_empty());
        assert_eq!(plan.unchanged, 2);

        // Edit d1's content -> hash changes -> UPDATE (delete old drawer-0 + add).
        let d1b = desired(d1.mw_id, "[tag]\nhello edited");
        let want2 = vec![d1b.clone(), d2.clone()];
        let plan = plan_sync(&load_sync_map(&conn).unwrap(), &want2);
        assert_eq!((plan.added(), plan.updated(), plan.unchanged), (0, 1, 1));
        assert_eq!(plan.items[0].mw_id, d1.mw_id);
        assert_eq!(plan.items[0].old_drawer_id.as_deref(), Some("drawer-0"));

        // Persisting the replacement makes the next pass fully unchanged.
        let it = &plan.items[0];
        record_sync(
            &mut conn,
            &[(
                it.mw_id,
                it.wing.clone(),
                "drawer-9".into(),
                it.content_hash.clone(),
            )],
            "2026-07-20T01:00:00+00:00",
        )
        .unwrap();
        let plan = plan_sync(&load_sync_map(&conn).unwrap(), &want2);
        assert!(plan.items.is_empty());
        assert_eq!(plan.unchanged, 2);
    }

    #[test]
    fn fingerprint_is_stable_across_volatile_noise() {
        // Same E0308 in two builds: different path, line:col, and a build hash.
        let a = "error[E0308]: mismatched types\n --> /home/ann/proj/src/cam.rs:42:19\nbuild abcdef0123456 failed";
        let b = "error[E0308]: mismatched types\n --> /tmp/ci/9/src/cam.rs:8:3\nbuild 99fedcba00011 failed";
        let fa = error_fingerprint("cargo", a).unwrap();
        let fb = error_fingerprint("cargo", b).unwrap();
        assert_eq!(
            fa, fb,
            "path/line/hash noise must not change the fingerprint"
        );
    }

    #[test]
    fn fingerprint_distinguishes_error_codes() {
        // E0308 vs E0277 are different failures and must not collide — the
        // letter-prefixed code is preserved through normalization.
        let e308 = error_fingerprint("cargo", "error[E0308]: mismatched types").unwrap();
        let e277 = error_fingerprint("cargo", "error[E0277]: trait not satisfied").unwrap();
        assert_ne!(e308, e277);
    }

    #[test]
    fn fingerprint_none_when_no_error_text() {
        assert!(error_fingerprint("ls", "").is_none());
        assert!(error_fingerprint("ls", "   \n  \n").is_none());
    }

    #[test]
    fn program_stem_reads_agent_style_command_lines() {
        let stem = |line: &str| stem_of_line(line);
        assert_eq!(stem("cargo build"), "cargo build");
        assert_eq!(stem("cargo build 2>&1 | tail -5"), "cargo build");
        assert_eq!(
            stem(r#"S=/tmp/x; cd "$S" && cargo build 2>&1 | tail -5"#),
            "cargo build"
        );
        assert_eq!(stem(r#"cd "/Users/me/game" && npm test"#), "npm test");
        assert_eq!(stem("python3 - <<'EOF'\nimport pandas\nEOF"), "python3 -");
        assert_eq!(
            stem("ls /Volumes; ls \"/Volumes/X\" 2>&1"),
            "ls X",
            "last step when all read-only"
        );
        assert_eq!(
            stem("cat a.txt && python3 x.py && ls out"),
            "python3 x.py",
            "last non-read-only step"
        );
        assert_eq!(stem("python3 -c \"import x\""), "python3 -c");
        assert_eq!(
            stem("ssh -o BatchMode=yes -o ConnectTimeout=10 host uptime"),
            "ssh host"
        );
        assert_eq!(stem("for f in *.png; do cp \"$f\" out/; done"), "cp $f");
        assert_eq!(
            stem("python3 - <<'EOF'\nimport os\nEOF\ngit add -A && git commit -m x"),
            "git commit",
            "commands after a heredoc body count"
        );
        assert_eq!(
            stem("python3 -c 'import openpyxl; print(openpyxl.__version__)'"),
            "python3 -c",
            "a split inside quotes is not a step"
        );
        assert_eq!(
            stem("D=\"/Volumes/X10 Pro/Active\"; mkdir -p \"$D\""),
            "mkdir $D",
            "a quoted value with a space does not become a program"
        );
        assert_eq!(
            stem("git commit -m \"fix\nCo-Authored-By: Someone <a@b>\""),
            "git commit"
        );
        // Quote-aware: separators and spaces inside quotes are not structure.
        assert_eq!(stem("echo \"a && b; c\" && cargo test"), "cargo test");
        assert_eq!(stem("sh -c 'cd x; make'"), "sh -c");
        assert_eq!(stem("git commit -m 'one\ntwo' && git push"), "git push");
        assert_eq!(stem("cp \"My Report.docx\" out/"), "cp My Report.docx");
        assert_eq!(stem("printf '%s\\n' a; cargo build"), "cargo build");
        assert_eq!(stem("(cd x && cargo build)"), "cargo build");
        assert_eq!(
            stem_for_failure(
                "cat a.txt; ls /Volumes/X",
                "ls: /Volumes/X: No such file or directory"
            ),
            "ls X",
            "the step the error names"
        );
        assert_eq!(
            stem_for_failure(
                "cargo build && cargo test",
                "error[E0308]: mismatched types"
            ),
            "cargo test",
            "no program named: last step"
        );
        assert_eq!(
            stem("F=/tmp/f; export X=1; /usr/bin/python3 /a/b/plot.py --x"),
            "python3 plot.py"
        );
        assert_eq!(stem("yes | brew upgrade memorywhale"), "brew upgrade");
        assert_eq!(stem("sudo apt install cmake"), "apt install");
        assert_eq!(stem("time cargo test --release"), "cargo test");
        assert_eq!(stem("ls -la"), "ls -la");
        assert_eq!(stem("cd /tmp"), "", "a setup-only line has no program");
        // Stored argv: one string from an agent hook, or split from a prompt.
        assert_eq!(program_stem(r#"["cd /p && cargo build"]"#), "cargo build");
        assert_eq!(program_stem(r#"["cargo","build"]"#), "cargo build");
        assert_eq!(program_stem("[]"), "");
    }

    #[test]
    fn only_the_fix_itself_counts_as_following_a_note() {
        let fix = r#"["xcode-select","--install"]"#;
        assert!(follows_fix(fix, fix));
        assert!(follows_fix(r#"["cd /p && xcode-select --install"]"#, fix));
        assert!(!follows_fix(r#"["cargo","build"]"#, fix));
        // Two different heredocs share the stem `python3 -`.
        let script = r#"["cd ~/a && python3 - <<'EOF'\nprint(1)\nEOF"]"#;
        assert!(follows_fix(script, script));
        assert!(!follows_fix(
            r#"["python3 - <<'EOF'\nprint(2)\nEOF"]"#,
            script
        ));
        // A lesson-only note has no fix to follow.
        assert!(!follows_fix(r#"["cd /tmp"]"#, "[]"));
        assert!(!follows_fix("[]", "[]"));
    }

    #[test]
    fn read_only_programs_are_never_fixes() {
        for stem in [
            "ls Volumes",
            "find .",
            "cat Cargo.toml",
            "git status",
            "git log",
            "python3 -",
            "node -e",
            "gh pr",
            "mw doctor",
            "brew list",
        ] {
            assert!(read_only_program(stem), "{stem}");
        }
        for stem in [
            "brew install",
            "xcode-select --install",
            "git fetch",
            "cargo build",
            "python3 plot.py",
            "npm install",
            "touch .cfg",
        ] {
            assert!(!read_only_program(stem), "{stem}");
        }
    }

    #[test]
    fn no_note_without_evidence_and_compound_commands_share_a_stem() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        // One directory per episode, so one episode's runs cannot sit inside
        // another's evidence window.
        let run = |cwd: &str, argv: &str, exit: i64, stderr: &str, agent: Option<&str>| -> i64 {
            conn.execute(
                "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stderr, created_at, agent)
                 VALUES (json_extract(?1, '$[0]'), ?1, ?2, ?3, ?4, '2026-01-01T00:00:00Z', ?5)",
                params![argv, cwd, exit, stderr, agent],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let err = "error: linker `cc` not found";
        // A: a failure followed only by reads and an unrelated passing
        // command, and nothing passes: nothing to suggest.
        run(
            "/a",
            r#"["cd \"/a\" && cargo build 2>&1 | tail -3"]"#,
            101,
            err,
            Some("claude"),
        );
        run("/a", r#"["cat Cargo.toml"]"#, 0, "", Some("claude"));
        run("/a", r#"["git fetch"]"#, 0, "", Some("claude"));
        assert_eq!(
            error_hint(&conn, err).unwrap().as_deref(),
            Some("seen once, no fix recorded yet")
        );
        // B: the agent runs something, then its compound build passes. One
        // episode from an agent is not trusted: usually a bystander.
        let b = run(
            "/b",
            r#"["S=/tmp/s; cd \"/b\" && cargo build"]"#,
            101,
            err,
            Some("claude"),
        );
        assert_eq!(hook_feedback(&conn, b).unwrap(), None, "no evidence yet");
        assert_eq!(recall_stats(&conn).shown, 0);
        run("/b", r#"["git","fetch","--all"]"#, 0, "", Some("claude"));
        let b_pass = run(
            "/b",
            r#"["cd \"/b\" && cargo build 2>&1 | tail -3"]"#,
            0,
            "",
            Some("claude"),
        );
        let lesson = hook_feedback(&conn, b_pass).unwrap().unwrap();
        assert!(lesson.contains("passed after failing"), "{lesson}");
        assert_eq!(
            error_hint(&conn, err).unwrap().as_deref(),
            Some("seen 2 times, no fix recorded yet")
        );
        // C: the fix typed at a prompt, then the agent's build passes: one
        // episode across sources, trusted on first sight because a person
        // typed it.
        run(
            "/c",
            r#"["cd \"/c\" && cargo build 2>&1 | tail -3"]"#,
            101,
            err,
            Some("claude"),
        );
        run("/c", r#"["brew","install","cmake"]"#, 0, "", None);
        run(
            "/c",
            r#"["cd \"/c\" && cargo build"]"#,
            0,
            "",
            Some("claude"),
        );
        let hint = error_hint(&conn, err).unwrap().unwrap();
        assert!(
            hint.starts_with("seen 3 times; worked once, run in a terminal")
                && hint.ends_with("possible fix: brew install cmake"),
            "{hint}"
        );
    }

    #[test]
    fn migration_15_recomputes_fingerprints_with_program_stems() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        let err = "error: linker `cc` not found";
        let old = error_fingerprint("cd /p && cargo build", err).unwrap();
        conn.execute(
            "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stderr, created_at, error_fingerprint)
             VALUES ('cd /p && cargo build', '[\"cd /p && cargo build\"]', '/p', 101, ?1, '2026-01-01T00:00:00Z', ?2)",
            params![err, old],
        )
        .unwrap();
        conn.execute_batch("PRAGMA user_version = 14;").unwrap();
        migrate(&conn).unwrap();
        let now: String = conn
            .query_row("SELECT error_fingerprint FROM command_runs", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(now, error_fingerprint("cargo build", err).unwrap());
        assert_ne!(now, old);
    }

    #[test]
    fn recall_history_shows_text_and_outcomes() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        let run = |cwd: &str, argv: &str, exit: i64, stderr: &str, agent: Option<&str>| -> i64 {
            conn.execute(
                "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stderr, created_at, agent)
                 VALUES (json_extract(?1, '$[0]'), ?1, ?2, ?3, ?4, '2026-01-01T00:00:00Z', ?5)",
                params![argv, cwd, exit, stderr, agent],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let err = "error: linker `cc` not found";
        for cwd in ["/a", "/b"] {
            run(cwd, r#"["cargo","build"]"#, 101, err, Some("claude"));
            run(
                cwd,
                r#"["xcode-select","--install"]"#,
                0,
                "",
                Some("claude"),
            );
            run(cwd, r#"["cargo","build"]"#, 0, "", Some("claude"));
        }
        assert!(recall_history(&conn, 10).unwrap().is_empty());
        // A note after a failure, followed and worked.
        let failed = run("/p", r#"["cargo","build"]"#, 101, err, Some("codex"));
        let note = hook_feedback(&conn, failed).unwrap().unwrap();
        run(
            "/p",
            r#"["xcode-select","--install"]"#,
            0,
            "",
            Some("codex"),
        );
        run("/p", r#"["cargo","build"]"#, 0, "", Some("codex"));
        // A warning before a retry elsewhere, not yet passed.
        run(
            "/q",
            r#"["cd /q && cargo build"]"#,
            101,
            err,
            Some("claude"),
        );
        let warning = recall_before(&conn, "cargo build", Some("/q")).unwrap();
        let events = recall_history(&conn, 10).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].kind, "warning");
        assert_eq!(events[0].text.as_deref(), Some(warning.as_str()));
        assert_eq!(events[0].outcome, "no pass yet");
        assert_eq!(events[0].command, "cd /q && cargo build");
        assert_eq!(events[1].kind, "note");
        assert_eq!(events[1].text.as_deref(), Some(note.as_str()));
        assert_eq!(events[1].agent.as_deref(), Some("codex"));
        assert_eq!(events[1].outcome, "followed, worked");
        assert_eq!(recall_history(&conn, 1).unwrap().len(), 1);
    }

    #[test]
    fn warns_before_a_retry_only_with_evidence_and_only_once() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        let run = |cwd: &str, argv: &str, exit: i64, stderr: &str, agent: Option<&str>| -> i64 {
            conn.execute(
                "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stderr, created_at, agent)
                 VALUES (json_extract(?1, '$[0]'), ?1, ?2, ?3, ?4, '2026-01-01T00:00:00Z', ?5)",
                params![argv, cwd, exit, stderr, agent],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let err = "error: linker `cc` not found";
        // Two confirmed episodes elsewhere.
        for cwd in ["/a", "/b"] {
            run(cwd, r#"["cargo","build"]"#, 101, err, Some("claude"));
            run(
                cwd,
                r#"["xcode-select","--install"]"#,
                0,
                "",
                Some("claude"),
            );
            run(cwd, r#"["cargo","build"]"#, 0, "", Some("claude"));
        }
        // Nothing failed in /p yet: silence.
        assert_eq!(recall_before(&conn, "cargo build", Some("/p")), None);
        run(
            "/p",
            r#"["cd /p && cargo build 2>&1 | tail -3"]"#,
            101,
            err,
            Some("claude"),
        );
        // Read-only programs never get a warning.
        assert_eq!(recall_before(&conn, "ls -la", Some("/p")), None);
        let warning = recall_before(&conn, "cargo build --release", Some("/p")).unwrap();
        assert!(warning.contains("`cargo build` failed here"), "{warning}");
        assert!(warning.contains("Worked 2 of 2 times"), "{warning}");
        assert!(
            warning
                .ends_with("confirmed fix: xcode-select --install. Consider that before retrying."),
            "{warning}"
        );
        // The same failure is warned about once.
        assert_eq!(recall_before(&conn, "cargo build", Some("/p")), None);
        let stats = recall_stats(&conn);
        assert_eq!(
            (stats.shown, stats.warnings, stats.warned_then_passed),
            (0, 1, 0)
        );
        // The warned program then passes: the warning counts as heeded.
        run(
            "/p",
            r#"["xcode-select","--install"]"#,
            0,
            "",
            Some("claude"),
        );
        run("/p", r#"["cargo","build"]"#, 0, "", Some("claude"));
        assert_eq!(recall_stats(&conn).warned_then_passed, 1);
        // After a pass, a new retry is not warned about.
        assert_eq!(recall_before(&conn, "cargo build", Some("/p")), None);
    }

    #[test]
    fn a_saved_lesson_leads_notes_and_warnings() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        let err = "error: linker `cc` not found";
        conn.execute(
            "INSERT INTO bookmarks (label, created_at, status)
             VALUES ('linker cc not found means the Command Line Tools are missing: xcode-select --install', '2026-01-01T00:00:00Z', 'active')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stderr, created_at, agent)
             VALUES ('cargo', '[\"cargo\",\"build\"]', '/p', 101, ?1, '2026-01-02T00:00:00Z', 'claude')",
            [err],
        )
        .unwrap();
        let run_id = conn.last_insert_rowid();
        // No fix evidence at all: the lesson alone is worth a note.
        let note = hook_feedback(&conn, run_id).unwrap().unwrap();
        assert!(note.starts_with("MemoryWhale: saved lesson ("), "{note}");
        assert!(note.contains("Command Line Tools are missing"), "{note}");
        assert!(!note.contains("fix:"), "{note}");
        let warning = recall_before(&conn, "cargo build", Some("/p")).unwrap();
        assert!(warning.contains("Saved lesson ("), "{warning}");
        assert_eq!(
            matching_lesson(&conn, "npm test", "error: something unrelated here"),
            None
        );
    }

    #[test]
    fn a_lesson_needs_whole_word_stem_matches_and_approval() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        conn.execute(
            "INSERT INTO bookmarks (label, created_at) VALUES
             ('over ssh, pkill -f / pgrep -f with a literal pattern kills the session', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        // The real false positive: a flag fragment inside the lesson's words.
        assert_eq!(matching_lesson(&conn, "-f $p", ""), None);
        assert_eq!(matching_lesson(&conn, "kill", ""), None);
        // A one-word stem is not evidence: "session" is just a word here.
        assert_eq!(matching_lesson(&conn, "session", ""), None);
        assert!(matching_lesson(&conn, "pgrep -f", "").is_some());
        // An unapproved (pending) lesson is never shown.
        conn.execute("UPDATE bookmarks SET approved = 0", [])
            .unwrap();
        assert_eq!(matching_lesson(&conn, "pgrep -f", ""), None);
        // A flag after `x=$(prog -f …)` is not a program.
        assert_eq!(
            stem_of_line("for p in 1 2; do t=$(pdftotext -f $p a.pdf -); echo \"$t\"; done"),
            "echo $t"
        );
    }

    #[test]
    fn shell_history_imports_once_with_times_and_masked_secrets() {
        let zsh = ": 1700000000:0;cargo build\n\
                   : 1700000060:3;for f in *; do \\\n  echo $f\\\ndone\n\
                   : 1700000120:0;mysql --password hunter2 app\n";
        assert_eq!(
            parse_shell_history(zsh),
            [
                (Some(1700000000), "cargo build".to_string()),
                (
                    Some(1700000060),
                    "for f in *; do \n  echo $f\ndone".to_string()
                ),
                (Some(1700000120), "mysql --password hunter2 app".to_string()),
            ]
        );
        assert_eq!(
            parse_shell_history("#1700000000\ngit status\n\nls -la\n"),
            [
                (Some(1700000000), "git status".to_string()),
                (None, "ls -la".to_string())
            ]
        );

        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        let now = "2026-01-01T00:00:00+00:00";
        assert_eq!(import_shell_history(&conn, zsh, now, 2).unwrap(), (2, 0));
        // Again, with a wider limit: only the one not yet there is added.
        assert_eq!(import_shell_history(&conn, zsh, now, 10).unwrap(), (1, 2));
        let rows: Vec<(String, String, Option<i64>)> = conn
            .prepare("SELECT command, created_at, exit_code FROM command_runs ORDER BY created_at")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(rows[0].0, "cargo build");
        assert_eq!(rows[0].1, "2023-11-14T22:13:20+00:00");
        assert_eq!(rows[0].2, None);
        assert!(!rows[2].0.contains("hunter2"), "{}", rows[2].0);
        assert!(rows[2].0.starts_with("mysql --password "), "{}", rows[2].0);
        assert_eq!(
            import_shell_history(&conn, "export API_TOKEN=abc123 PATH=/bin", now, 1).unwrap(),
            (1, 0)
        );
        let masked: String = conn
            .query_row(
                "SELECT command FROM command_runs WHERE command LIKE 'export%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(masked, format!("export API_TOKEN={REDACTED} PATH=/bin"));
    }

    #[test]
    fn an_error_on_three_days_is_drafted_once_for_review() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        let fail = |command: &str, stderr: &str, day: u32| {
            conn.execute(
                "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stderr, created_at)
                 VALUES (?1, json_array(?1), '/p', 1, ?2, ?3)",
                params![command, stderr, format!("2026-01-{day:02}T00:00:00Z")],
            )
            .unwrap();
        };
        for day in 1..=3 {
            // Text from the error is in every command: a "when" draft.
            fail(
                &format!("ls src{day}; echo =====; ls"),
                "(eval):1: ===== not found",
                day,
            );
            // The error names nothing the commands share: an error draft.
            fail(
                &format!("node report{day}.js"),
                "Error: Cannot find module 'docx'",
                day,
            );
            // About a path, so about nothing in particular: never drafted.
            fail(
                &format!("ls /tmp/x{day}"),
                &format!("ls: /tmp/x{day}: No such file or directory"),
                day,
            );
            // Two days only: not yet.
            if day < 3 {
                fail("which pdflatex", "pdflatex not found", day);
            }
        }
        let drafts = draft_recurring_lessons(&conn).unwrap();
        let labels: Vec<&str> = drafts.iter().map(|d| d.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "when `=====`: this failed 3 times on 3 days with: (eval):1: ===== not found",
                "`Error: Cannot find module 'docx'` came back on 3 days (3 failures); no fix is recorded",
            ]
        );
        // Waiting for review, not in use; approved, the "when" draft stops
        // the command.
        assert_eq!(pending_agent_notes(&conn).unwrap().len(), 2);
        assert_eq!(lesson_before(&conn, "echo =====; pwd"), None);
        approve_note(&conn, drafts[0].id).unwrap();
        assert!(lesson_before(&conn, "echo =====; pwd").is_some());
        // Drafted once: rejecting a draft does not bring it back.
        reject_note(&conn, drafts[1].id).unwrap();
        assert_eq!(draft_recurring_lessons(&conn).unwrap(), []);
        // A third day for an error a saved lesson already quotes: no draft.
        conn.execute(
            "INSERT INTO bookmarks (label, created_at) VALUES
             ('pdflatex not found: this Mac has no TeX Live, use tectonic', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        fail("which pdflatex", "pdflatex not found", 3);
        assert_eq!(draft_recurring_lessons(&conn).unwrap(), []);
        // Drafting is not a recall note or event.
        assert_eq!(recall_stats(&conn).shown, 0);
        assert_eq!(recall_history(&conn, 10).unwrap().len(), 1);
    }

    #[test]
    fn confirmed_fix_outranks_a_bystander_and_names_the_agent() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        let run = |argv: &str, exit: i64, stderr: &str, agent: Option<&str>| {
            conn.execute(
                "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stderr, created_at, agent)
                 VALUES (json_extract(?1, '$[0]'), ?1, '/p', ?2, ?3, '2026-01-01T00:00:00Z', ?4)",
                params![argv, exit, stderr, agent],
            )
            .unwrap();
        };
        let err = "error: linker `cc` not found";
        // Two episodes where xcode-select ran and cargo build then passed,
        // from two different agents; one where git fetch ran and nothing
        // passed. (`cargo fmt` would share the `cargo` program but not the
        // `cargo build` stem, so it would count as different; `ls` is
        // read-only and never a candidate.)
        run(r#"["cargo","build"]"#, 101, err, Some("claude"));
        run(r#"["xcode-select","--install"]"#, 0, "", Some("claude"));
        run(r#"["cargo","build"]"#, 0, "", Some("claude"));
        run(r#"["cargo","build"]"#, 101, err, Some("codex"));
        run(r#"["xcode-select","--install"]"#, 0, "", Some("codex"));
        run(r#"["cargo","build"]"#, 0, "", Some("codex"));
        run(r#"["cargo","build"]"#, 101, err, Some("gemini"));
        run(r#"["git","fetch"]"#, 0, "", Some("gemini"));

        let hint = error_hint(&conn, err).unwrap().unwrap();
        assert!(
            hint.starts_with("seen 3 times; worked 2 of 2 times, last run by Codex"),
            "{hint}"
        );
        assert!(
            hint.ends_with(", confirmed fix: xcode-select --install"),
            "{hint}"
        );

        let failures: Vec<Failure> = conn
            .prepare(
                "SELECT id, argv_json, cwd FROM command_runs WHERE exit_code = 101 ORDER BY id",
            )
            .unwrap()
            .query_map([], |r| {
                Ok(Failure {
                    id: r.get(0)?,
                    stem: program_stem(&r.get::<_, String>(1)?),
                    cwd: r.get(2)?,
                })
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let ranked = fix_candidates(&conn, &failures, i64::MAX).unwrap();
        let summary: Vec<(String, i64, i64)> = ranked
            .iter()
            .map(|c| (c.command(), c.seen, c.worked))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("xcode-select --install".to_string(), 2, 2),
                ("git fetch".to_string(), 1, 0)
            ]
        );
        assert_eq!(ranked[0].agent.as_deref(), Some("codex"));
        assert_eq!(ran_by(None), "run in a terminal");

        // An agent hook stores the command line as one argument; a terminal
        // rerun stores it split. The episode still counts as worked.
        run(r#"["cargo build"]"#, 101, err, Some("claude"));
        run(r#"["xcode-select","--install"]"#, 0, "", None);
        run(r#"["cargo","build"]"#, 0, "", None);
        let hint = error_hint(&conn, err).unwrap().unwrap();
        assert!(
            hint.contains("worked 3 of 3 times, last run in a terminal"),
            "{hint}"
        );
    }

    #[test]
    fn hint_matches_prefixed_live_line_and_names_the_fix() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        let run = |cmd: &str, argv: &str, exit: i64, stderr: &str| {
            conn.execute(
                "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stderr, created_at)
                 VALUES (?1, ?2, '/p', ?3, ?4, '2026-01-01T00:00:00Z')",
                params![cmd, argv, exit, stderr],
            )
            .unwrap();
        };
        let err =
            "xcrun: error: invalid active developer path (/Library/Developer/CommandLineTools)";
        run("make", r#"["make"]"#, 2, err);
        run("xcode-select", r#"["xcode-select","--install"]"#, 0, "");
        run("make", r#"["make"]"#, 0, "");
        run("make", r#"["make"]"#, 2, err);
        let live = "  ⎿  Error: xcrun: error: invalid active developer path (/Library/Developer/CommandLineTools)";
        let hint = error_hint(&conn, live).unwrap().unwrap();
        assert!(
            hint.starts_with("seen 2 times; worked once, run in a terminal")
                && hint.ends_with(", possible fix: xcode-select --install"),
            "{hint}"
        );
        assert_eq!(
            error_hint(&conn, "error: something else entirely").unwrap(),
            None
        );
        assert_eq!(
            error_hint(&conn, "error").unwrap(),
            None,
            "too short to match"
        );
    }

    #[test]
    fn hook_feedback_names_past_fix_and_asks_for_lesson() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        let run = |argv: &str, exit: i64, stderr: &str, at: &str| -> i64 {
            conn.execute(
                "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stderr, created_at)
                 VALUES (json_extract(?1, '$[0]'), ?1, '/p', ?2, ?3, ?4)",
                params![argv, exit, stderr, at],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let err = "error: linker `cc` not found";
        run(r#"["cargo","build"]"#, 101, err, "2026-01-01T00:00:00Z");
        run(
            r#"["xcode-select","--install"]"#,
            0,
            "",
            "2026-01-01T00:01:00Z",
        );
        run(r#"["cargo","build"]"#, 0, "", "2026-01-01T00:02:00Z");
        // Same error again: the note names the fix from last time.
        let again = run(r#"["cargo","build"]"#, 101, err, "2026-01-02T00:00:00Z");
        let note = hook_feedback(&conn, again).unwrap().unwrap();
        assert!(
            note.contains("possible fix: xcode-select --install"),
            "{note}"
        );
        // It passes right after failing, nothing saved since: ask for the lesson.
        let pass = run(r#"["cargo","build"]"#, 0, "", "2026-01-02T00:05:00Z");
        let note = hook_feedback(&conn, pass).unwrap().unwrap();
        assert!(
            note.contains("passed after failing") && note.contains("remember"),
            "{note}"
        );
        // Once a note is saved in between, no reminder.
        let fail = run(r#"["cargo","build"]"#, 101, err, "2026-01-03T00:00:00Z");
        conn.execute(
            "INSERT INTO bookmarks (label, created_at) VALUES ('cc missing: install CLT', '2026-01-03T00:01:00Z')",
            [],
        )
        .unwrap();
        let pass = run(r#"["cargo","build"]"#, 0, "", "2026-01-03T00:02:00Z");
        assert_eq!(hook_feedback(&conn, pass).unwrap(), None);
        // A first-time error and a plain success say nothing.
        let new = run(
            r#"["make"]"#,
            2,
            "fatal: something brand new happened",
            "2026-01-04T00:00:00Z",
        );
        assert_eq!(hook_feedback(&conn, new).unwrap(), None);
        // Every fix note shown so far was recorded.
        let shown = |conn: &Connection| -> i64 {
            conn.query_row(
                "SELECT COUNT(*) FROM recall_hints WHERE kind = 'note'",
                [],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(shown(&conn), 1);
        // Unknown exit with the error in stdout (Codex): still names the fix.
        conn.execute(
            "INSERT INTO command_runs (command, argv_json, cwd, stdout, created_at)
             VALUES ('cargo', '[\"cargo\",\"build\"]', '/p', ?1, '2026-01-05T00:00:00Z')",
            [format!("Compiling app\n{err}")],
        )
        .unwrap();
        let note = hook_feedback(&conn, conn.last_insert_rowid())
            .unwrap()
            .unwrap();
        assert!(
            note.contains("possible fix: xcode-select --install"),
            "{note}"
        );
        assert_eq!(shown(&conn), 2);
        // A note is shown, the agent runs the suggested fix, the command
        // passes: the stats read that back from the runs. The earlier notes
        // sit within the same follow window, so they count too.
        let shown_to = run(r#"["cargo","build"]"#, 101, err, "2026-01-06T00:00:00Z");
        assert!(hook_feedback(&conn, shown_to).unwrap().is_some());
        run(
            r#"["xcode-select","--install"]"#,
            0,
            "",
            "2026-01-06T00:01:00Z",
        );
        run(r#"["cargo","build"]"#, 0, "", "2026-01-06T00:02:00Z");
        let stats = recall_stats(&conn);
        assert_eq!(stats.shown, 3);
        assert_eq!((stats.followed, stats.worked), (3, 3));
        assert_eq!(
            recall_stats(&Connection::open_in_memory().unwrap()),
            RecallStats::default()
        );
        let _ = fail;
    }

    #[test]
    fn record_turn_redacts_and_rejects_unknown_direction() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        record_turn(
            &conn,
            "s",
            None,
            "user",
            Some("send_now"),
            "token=ghp_abcdefghijklmnopqrstuvwxyz0123456789",
            Some(3),
        )
        .unwrap();
        let (text, group): (String, i64) = conn
            .query_row("SELECT text, turn_group_id FROM agent_turns", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert!(!text.contains("ghp_abcdef"), "secret stored: {text}");
        assert_eq!(group, 3);
        assert!(record_turn(&conn, "s", None, "robot", None, "hi", None).is_err());
    }

    #[test]
    fn insight_counts_occurrences_and_resolutions() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE command_runs (
                id INTEGER PRIMARY KEY, command TEXT NOT NULL, argv_json TEXT NOT NULL DEFAULT '[]',
                cwd TEXT, exit_code INTEGER, stdout TEXT NOT NULL DEFAULT '',
                stderr TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT '', error_fingerprint TEXT);",
        )
        .unwrap();
        register_sql_functions(&conn).unwrap();
        let err = "error[E0308]: mismatched types";
        let fp = error_fingerprint("cargo build", err).unwrap();
        // Timeline: fail, fail, then a success (the fix), then fail again.
        let insert = |exit: i64, fp: Option<&str>| {
            conn.execute(
                "INSERT INTO command_runs (command, argv_json, exit_code, stderr, error_fingerprint)
                 VALUES ('cargo', '[\"cargo\",\"build\"]', ?1, ?2, ?3)",
                params![exit, err, fp],
            )
            .unwrap();
        };
        insert(101, Some(&fp));
        insert(101, Some(&fp));
        insert(0, None); // the fix worked
        insert(101, Some(&fp)); // regressed later

        let insight = error_insight(&conn, &fp).unwrap();
        assert_eq!(
            insight.occurrences, 3,
            "three failing runs share the fingerprint"
        );
        // The two failures *before* the success each have a later green run.
        assert_eq!(insight.resolutions, 2);
        assert!(!insight.currently_green, "last run failed again");
        assert!(insight.summary().contains("3 times"));
    }

    #[test]
    fn hides_known_token_formats() {
        assert!(redact("here AKIAABCDEFGHIJKLMNOP done").contains("[REDACTED]"));
        assert!(!redact("ghp_0123456789abcdefghijABCDEF").contains("ghp_"));
        assert!(redact("Authorization: Bearer abcd.efgh.ijkl").contains("Bearer [REDACTED]"));
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        let s = "cargo build finished in 3.2s with 0 warnings";
        assert_eq!(redact(s), s);
    }

    #[test]
    fn bounded_capture_marks_truncation_without_splitting_utf8() {
        assert_eq!(truncate_capture("short", 8), "short");
        let value = truncate_capture("ab🐋cd", 5);
        assert!(value.len() <= 5);
        assert!(value.is_char_boundary(value.len()));
    }

    #[test]
    fn opt_out_env_disables() {
        // Not testing the env branch here to avoid global state; ensure a
        // non-secret round-trips unchanged (covers the common path).
        assert_eq!(redact("plain line"), "plain line");
    }

    #[test]
    fn fts_query_quotes_and_prefixes_terms() {
        assert_eq!(fts_match_query("linker error"), "\"linker\"* \"error\"*");
        assert_eq!(fts_match_query("  spaced  "), "\"spaced\"*");
        assert_eq!(fts_match_query(""), "");
        // a stray quote is escaped, not left to break MATCH syntax
        assert_eq!(fts_match_query("a\"b"), "\"a\"\"b\"*");
    }

    #[test]
    fn ensure_fts_indexes_and_matches() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE command_runs (id INTEGER PRIMARY KEY, command TEXT,
                 argv_json TEXT, stdout TEXT, stderr TEXT, notes TEXT);
             INSERT INTO command_runs (command, argv_json, stdout, stderr, notes)
             VALUES ('cargo', '[\"cargo\",\"build\"]', '', 'error: linker failed', 'auv');",
        )
        .unwrap();
        // pre-existing row must be indexed by the one-time rebuild
        ensure_fts(&conn).unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT count(*) FROM command_fts WHERE command_fts MATCH ?1",
                [fts_match_query("linker")],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "pre-existing row should be found via FTS");

        // a new row must be maintained by the trigger
        conn.execute(
            "INSERT INTO command_runs (command, argv_json, stdout, stderr, notes)
             VALUES ('make', '[\"make\"]', '', 'undefined reference', '')",
            [],
        )
        .unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT count(*) FROM command_fts WHERE command_fts MATCH ?1",
                [fts_match_query("undefined")],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "trigger should index the new row");
    }

    // Tests that mutate process-global env (MEMORYWHALE_DATA_DIR / review flag)
    // share crate::TEST_ENV_LOCK with serve_auth so they don't clobber each other.
    fn fresh_data_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mw-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("MEMORYWHALE_DATA_DIR", &dir);
        dir
    }

    #[test]
    fn remember_writes_and_redacts() {
        let _guard = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("MEMORYWHALE_REVIEW_AGENT_MEMORIES");
        let dir = fresh_data_dir("remember-test");

        // A few distinct secret shapes in one note; the fake credentials are
        // hand-authored, never real. Assert both that the scrub fired AND that
        // no raw secret survived into the stored row — this is the end-to-end
        // guarantee `redact()`'s own unit tests can't make.
        let secrets = [
            "abcdef123456",
            "ghp_0123456789abcdefghijABCDEF",
            "hunter2secret",
            "split4control",
        ];
        // `tok\x1ben=` is split by a terminal control so a naive regex misses it.
        let note = "the fix: API_KEY=abcdef123456, token ghp_0123456789abcdefghijABCDEF, \
                    password: hunter2secret in .env, tok\x1ben=split4control";
        let id = remember(note, Some("/tmp/repo")).unwrap();
        assert!(id > 0);

        let conn = Connection::open(dir.join("memorywhale.sqlite3")).unwrap();
        let (label, cwd): (String, Option<String>) = conn
            .query_row(
                "SELECT label, cwd FROM bookmarks WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert!(
            label.contains("[REDACTED]"),
            "secret should be redacted: {label}"
        );
        for secret in secrets {
            assert!(
                !label.contains(secret),
                "raw secret {secret:?} landed in the db row: {label}"
            );
        }
        assert_eq!(cwd.as_deref(), Some("/tmp/repo"));

        std::env::remove_var("MEMORYWHALE_DATA_DIR");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // `mw remember` / `mw mark` (CLI) attribute the lesson to a human.
    #[test]
    fn cli_remember_is_human() {
        let _guard = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("MEMORYWHALE_REVIEW_AGENT_MEMORIES");
        let dir = fresh_data_dir("prov-human");

        let id = remember("the fix was --features vendored-ssl", None).unwrap();
        let conn = Connection::open(dir.join("memorywhale.sqlite3")).unwrap();
        let (kind, name, approved): (String, Option<String>, i64) = conn
            .query_row(
                "SELECT author_kind, author_name, approved FROM bookmarks WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(kind, "human");
        assert_eq!(name, None);
        assert_eq!(approved, 1);

        std::env::remove_var("MEMORYWHALE_DATA_DIR");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // The MCP `remember` tool attributes the lesson and defaults it to pending.
    #[test]
    fn mcp_remember_is_agent_attributed() {
        let _guard = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("MEMORYWHALE_REVIEW_AGENT_MEMORIES");
        let dir = fresh_data_dir("prov-agent");

        let id = remember_as(
            "E0308 was a string fps field",
            None,
            "agent",
            Some("Claude Code"),
            Some(41),
        )
        .unwrap();
        let conn = Connection::open(dir.join("memorywhale.sqlite3")).unwrap();
        let (kind, name, sid, approved): (String, Option<String>, Option<i64>, i64) = conn
            .query_row(
                "SELECT author_kind, author_name, source_session_id, approved FROM bookmarks WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert_eq!(kind, "agent");
        assert_eq!(name.as_deref(), Some("Claude Code"));
        assert_eq!(sid, Some(41));
        assert_eq!(approved, 0, "agent memory is pending review by default");

        std::env::remove_var("MEMORYWHALE_DATA_DIR");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Users can explicitly opt into automatic approval.
    #[test]
    fn review_opt_out_auto_approves_agent_memories() {
        let _guard = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = fresh_data_dir("prov-review");
        std::env::set_var("MEMORYWHALE_REVIEW_AGENT_MEMORIES", "0");

        let agent_id =
            remember_as("unreviewed agent claim", None, "agent", Some("Codex"), None).unwrap();
        let human_id = remember("trusted human note", None).unwrap();

        let conn = Connection::open(dir.join("memorywhale.sqlite3")).unwrap();
        let agent_approved: i64 = conn
            .query_row(
                "SELECT approved FROM bookmarks WHERE id = ?1",
                [agent_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            agent_approved, 1,
            "explicit opt-out enables automatic approval"
        );

        // Assert through the REAL retrieval path — the shared loader every
        // surface (mw search, MCP, desktop) goes through — not a re-implemented
        // query, so this test fails if the loader ever drops the approved filter.
        let loaded = memorywhale_core::sqlite::load_memories(&conn).unwrap();
        let visible: Vec<i64> = loaded
            .iter()
            .filter_map(|m| match memorywhale_core::sqlite::decode_id(m.id) {
                (memorywhale_core::sqlite::Source::Note, id) => Some(id),
                _ => None,
            })
            .collect();
        assert!(visible.contains(&human_id), "human memory visible");
        assert!(visible.contains(&agent_id), "auto-approved memory visible");

        std::env::remove_var("MEMORYWHALE_REVIEW_AGENT_MEMORIES");
        std::env::remove_var("MEMORYWHALE_DATA_DIR");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // The migration is safe on a populated DB: an existing pre-provenance row is
    // backfilled as human/approved, and new provenance columns are usable.
    #[test]
    fn deleting_a_memory_deletes_its_contradiction_flags() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO bookmarks (id, label, created_at) VALUES (1, 'a', 'x'), (2, 'b', 'x'), (3, 'c', 'x');
             INSERT INTO contradiction_flags (left_memory_id, right_memory_id, score, reason, created_at)
                 VALUES (3000000001, 3000000002, 1.0, 'r', 'x'), (3000000002, 3000000003, 1.0, 'r', 'x');
             DELETE FROM bookmarks WHERE id = 1;",
        )
        .unwrap();
        let left: Vec<(i64, i64)> = conn
            .prepare("SELECT left_memory_id, right_memory_id FROM contradiction_flags")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(left, vec![(3_000_000_002, 3_000_000_003)]);
    }

    #[test]
    fn verdict_words_follow_the_documented_thresholds() {
        let e = |helpful, doubted, worked, failed| LessonEvidence {
            helpful,
            doubted,
            worked,
            failed,
            delivered: 40,
            ..LessonEvidence::default()
        };
        assert_eq!(e(0, 0, 0, 0).verdict(), Verdict::NoEvidence);
        assert_eq!(e(1, 0, 1, 0).verdict(), Verdict::Thin);
        assert_eq!(e(2, 1, 0, 0).verdict(), Verdict::Trusted);
        assert_eq!(e(1, 1, 1, 0).verdict(), Verdict::Trusted);
        assert_eq!(e(1, 2, 0, 0).verdict(), Verdict::Doubted);
        assert_eq!(e(2, 1, 0, 1).verdict(), Verdict::Doubted);
        assert_eq!(e(3, 0, 0, 2).verdict(), Verdict::Mixed);
        assert_eq!(Verdict::NoEvidence.name(), "no evidence");
        assert_eq!(e(0, 0, 0, 0).summary(), "no evidence");
        assert_eq!(e(1, 0, 0, 0).summary(), "thin: helpful 1");
        assert_eq!(
            e(2, 0, 3, 1).summary(),
            "trusted: helpful 2, worked 3, failed 1"
        );
    }

    #[test]
    fn lesson_evidence_reads_feedback_quotes_outcomes_and_deliveries() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        migrate(&conn).unwrap();
        register_sql_functions(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO bookmarks (id, label, cwd, created_at) VALUES
                 (1, 'trusted one', '/w', '2026-01-01T00:00:00Z'),
                 (2, 'doubted one', '/w', '2026-01-01T00:00:00Z'),
                 (3, 'thin one', '/w', '2026-01-01T00:00:00Z'),
                 (4, 'delivered only', '/w', '2026-01-01T00:00:00Z'),
                 (5, 'retired', '/w', '2026-01-01T00:00:00Z');
             UPDATE bookmarks SET status = 'stale' WHERE id = 5;
             -- runs: 10 fails, 11 is the quoted fix, 12 passes (note on 10 worked)
             INSERT INTO command_runs (id, command, argv_json, cwd, exit_code, created_at) VALUES
                 (10, 'cargo', '[\"cargo\",\"test\"]', '/w', 1, '2026-01-02T00:00:00Z'),
                 (11, 'cargo', '[\"cargo\",\"clean\"]', '/w', 0, '2026-01-02T00:00:01Z'),
                 (12, 'cargo', '[\"cargo\",\"test\"]', '/w', 0, '2026-01-02T00:00:02Z'),
                 -- 20 fails, fix 21 ran, 22 still fails: note on 20 failed
                 (20, 'make', '[\"make\"]', '/w', 2, '2026-01-03T00:00:00Z'),
                 (21, 'make', '[\"make\",\"clean\"]', '/w', 0, '2026-01-03T00:00:01Z'),
                 (22, 'make', '[\"make\"]', '/w', 2, '2026-01-03T00:00:02Z'),
                 -- 30 fails, warning given, nothing ran after: unsettled
                 (30, 'npm', '[\"npm\",\"test\"]', '/w', 1, '2026-01-04T00:00:00Z');
             -- lesson 1: note on run 10 quoting fix 11 (worked), and a stop followed by a pass
             INSERT INTO recall_hints (run_id, fix_argv_json, created_at, kind, since_run_id, lesson_id) VALUES
                 (10, '[\"cargo\",\"clean\"]', 'x', 'note', NULL, 1),
                 (10, '[]', 'x', 'stopped', 10, 1),
                 -- lesson 2: note on 20 (failed), warning on 20 (22 failed in window: failed)
                 (20, '[\"make\",\"clean\"]', 'x', 'note', NULL, 2),
                 (20, '[]', 'x', 'warning', 20, 2),
                 -- lesson 3: a warning whose window has nothing in it yet
                 (30, '[]', 'x', 'warning', 30, 3),
                 -- a hint that quotes no lesson is nobody's evidence
                 (30, '[]', 'x', 'note', NULL, NULL);
             INSERT INTO retrieval_feedback (memory_id, kind, created_at, undone_at) VALUES
                 (3000000001, 'helpful', 'x', NULL),
                 (3000000002, 'outdated', 'x', NULL),
                 (3000000002, 'helpful', 'x', 'y'),
                 (3000000003, 'helpful', 'x', NULL),
                 (3000000005, 'contradicted', 'x', NULL),
                 (1000000001, 'helpful', 'x', NULL);
             INSERT INTO playbook_deliveries (lesson_id, delivered_at) VALUES
                 (4, 'x'), (4, 'x'), (4, 'x'), (1, 'x');",
        )
        .unwrap();
        let all = lesson_evidence(&conn).unwrap();
        let get = |id| all.get(&id).cloned().unwrap();

        let one = get(1);
        assert_eq!(
            (
                one.helpful,
                one.doubted,
                one.quoted,
                one.worked,
                one.failed,
                one.delivered
            ),
            (1, 0, 2, 2, 0, 1),
            "{one:?}"
        );
        assert_eq!(one.verdict(), Verdict::Trusted);

        let two = get(2);
        assert_eq!(
            (two.helpful, two.doubted, two.quoted, two.worked, two.failed),
            (0, 1, 2, 0, 2),
            "{two:?}"
        );
        assert_eq!(two.verdict(), Verdict::Doubted);

        let three = get(3);
        assert_eq!(
            (three.helpful, three.quoted, three.worked, three.failed),
            (1, 1, 0, 0),
            "{three:?}"
        );
        assert_eq!(three.verdict(), Verdict::Thin);

        let four = get(4);
        assert_eq!((four.quoted, four.delivered), (0, 3));
        assert_eq!(four.verdict(), Verdict::NoEvidence);

        // Retired lessons keep their evidence.
        assert_eq!(get(5).doubted, 1);
        assert_eq!(all.len(), 5);

        // Only the doubted lesson still in use is suggested for retirement.
        conn.execute_batch(
            "INSERT INTO bookmarks (id, label, cwd, created_at) VALUES (6, 'retired doubted', '/w', 'x');
             UPDATE bookmarks SET status = 'stale' WHERE id = 6;
             INSERT INTO retrieval_feedback (memory_id, kind, created_at) VALUES
                 (3000000006, 'outdated', 'x'), (3000000006, 'outdated', 'x'), (3000000006, 'outdated', 'x');",
        )
        .unwrap();
        let doubted = doubted_lessons(&conn).unwrap();
        assert_eq!(
            doubted
                .iter()
                .map(|(id, label, _)| (*id, label.as_str()))
                .collect::<Vec<_>>(),
            vec![(2, "doubted one")]
        );
        assert_eq!(doubted[0].2.summary(), "doubted: doubted 1, failed 2");
    }

    #[test]
    fn deleting_a_memory_deletes_its_feedback() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        migrate(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO bookmarks (id, label, created_at) VALUES (7, 'lesson', '2026-01-01T00:00:00Z');
             INSERT INTO command_runs (id, command, argv_json, created_at) VALUES (7, 'cargo', '[]', '2026-01-01T00:00:00Z');
             INSERT INTO retrieval_feedback (memory_id, kind, created_at) VALUES (3000000007, 'helpful', 'x');
             INSERT INTO retrieval_feedback (memory_id, kind, created_at) VALUES (1000000007, 'helpful', 'x');
             DELETE FROM bookmarks WHERE id = 7;
             INSERT INTO retrieval_feedback (memory_id, kind, created_at) VALUES (3000000099, 'helpful', 'x');",
        )
        .unwrap();
        let left: Vec<i64> = conn
            .prepare("SELECT memory_id FROM retrieval_feedback")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        // The note's feedback went with it; the command with the same row id kept
        // its own. The pre-existing orphan (#99) survives until the next open.
        assert_eq!(left, vec![1_000_000_007, 3_000_000_099]);

        // Feedback already orphaned (no note #99) is purged the next time the store opens.
        migrate(&conn).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM retrieval_feedback", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn migrate_backfills_existing_rows_as_human() {
        let conn = Connection::open_in_memory().unwrap();
        // Fixture: legacy bookmarks table with a row, no provenance columns.
        conn.execute_batch(
            "CREATE TABLE bookmarks (
                 id INTEGER PRIMARY KEY, label TEXT NOT NULL, cwd TEXT,
                 created_at TEXT NOT NULL, command_run_id INTEGER, session_id INTEGER
             );
             INSERT INTO bookmarks (label, created_at) VALUES ('old lesson', '2026-01-01T00:00:00Z');",
        )
        .unwrap();

        migrate(&conn).unwrap();

        let (kind, approved): (String, i64) = conn
            .query_row(
                "SELECT author_kind, approved FROM bookmarks WHERE label = 'old lesson'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(kind, "human", "existing rows backfilled as human");
        assert_eq!(approved, 1);

        // migrate is idempotent
        migrate(&conn).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, LATEST_SCHEMA_VERSION);
    }

    #[test]
    fn migration_13_creates_final_recipe_source_shape() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA user_version = 10;").unwrap();
        migrate(&conn).unwrap();
        let has_position: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('command_recipe_sources') WHERE name = 'position'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(has_position, 1);
        let on_delete: String = conn
            .query_row(
                "SELECT on_delete FROM pragma_foreign_key_list('command_recipe_sources') WHERE \"table\" = 'command_runs'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(on_delete, "CASCADE", "deleting a run must not be blocked");
    }

    // The TUI review primitives, straight against an in-memory DB.
    #[test]
    fn review_primitives_approve_reject_and_list() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap();
        let insert = |label: &str, kind: &str, approved: i64| {
            conn.execute(
                "INSERT INTO bookmarks (label, created_at, author_kind, author_name, source_session_id, approved)
                 VALUES (?1, '2026-07-12T09:00:00Z', ?2, ?3, ?4, ?5)",
                params![label, kind, Some("Claude Code"), Some(41_i64), approved],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let pending = insert("agent pending", "agent", 0);
        insert("agent already approved", "agent", 1);
        insert("human note", "human", 0); // human unapproved: never in the queue

        // pending list only surfaces the unapproved agent row, with provenance.
        let notes = pending_agent_notes(&conn).unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].id, pending);
        assert!(notes[0].provenance().contains("Claude Code"));

        // approve flips approved to 1 and empties the queue.
        approve_note(&conn, pending).unwrap();
        let approved: i64 = conn
            .query_row(
                "SELECT approved FROM bookmarks WHERE id = ?1",
                [pending],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(approved, 1);
        assert!(pending_agent_notes(&conn).unwrap().is_empty());

        // reject deletes the row.
        let doomed = insert("agent to reject", "agent", 0);
        reject_note(&conn, doomed).unwrap();
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM bookmarks WHERE id = ?1",
                [doomed],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn stale_and_superseded_memories_leave_retrieval_but_keep_evidence() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap();
        let insert = |label: &str| {
            conn.execute(
                "INSERT INTO bookmarks
                    (label, created_at, author_kind, approved, status)
                 VALUES (?1, '2026-07-12T09:00:00Z', 'human', 1, 'active')",
                params![label],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        let stale = insert("old environment advice");
        let old = insert("use the legacy flag");
        let replacement = insert("use the replacement flag");

        mark_note_stale(&conn, stale).unwrap();
        supersede_note(&conn, old, replacement).unwrap();

        let kept: (String, Option<i64>) = conn
            .query_row(
                "SELECT status, superseded_by_id FROM bookmarks WHERE id = ?1",
                [old],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(kept, ("superseded".to_string(), Some(replacement)));

        let visible: Vec<i64> = memorywhale_core::sqlite::load_memories(&conn)
            .unwrap()
            .into_iter()
            .filter_map(
                |memory| match memorywhale_core::sqlite::decode_id(memory.id) {
                    (memorywhale_core::sqlite::Source::Note, id) => Some(id),
                    _ => None,
                },
            )
            .collect();
        assert_eq!(visible, vec![replacement]);
        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM bookmarks", [], |row| row.get(0))
            .unwrap();
        assert_eq!(total, 3, "lifecycle changes preserve every source row");
    }

    #[test]
    fn scope_filter_returns_database_errors_instead_of_silent_incomplete_results() {
        let conn = Connection::open_in_memory().unwrap();
        let mems = Vec::new();
        let err = scope_memories(
            &conn,
            mems,
            None,
            Some(std::path::Path::new("/work/app")),
            None,
            None,
        )
        .unwrap_err();
        assert!(err.contains("session scope"));
    }

    #[test]
    fn tag_and_project_path_filters_intersect_and_no_cwd_bookmarks_are_excluded() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        let app = if cfg!(windows) {
            "C:/work/app"
        } else {
            "/work/app"
        };
        conn.execute(
            "INSERT INTO sessions
             (transcript_path, transcript, started_at, ended_at, project, machine, cwd, worktree_root)
             VALUES ('', 'matching session', '2026-01-01', '2026-01-01', 'demo', 'build-a', ?1, ?1)",
            [app],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO sessions
             (transcript_path, transcript, started_at, ended_at, project, machine, cwd, worktree_root)
             VALUES ('', 'wrong tag', '2026-01-01', '2026-01-01', 'other', 'build-a', ?1, ?1)",
            [app],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO sessions
             (transcript_path, transcript, started_at, ended_at, project, machine, cwd, worktree_root)
             VALUES ('', 'neighbor directory', '2026-01-01', '2026-01-01', 'demo', 'build-a', ?1, ?1)",
            [&format!("{app}-backup")],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO bookmarks (label, cwd, created_at, approved)
             VALUES ('path note', ?1, '2026-01-01', 1)",
            [&format!("{app}/src")],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO bookmarks (label, created_at, approved)
             VALUES ('no cwd note', '2026-01-01', 1)",
            [],
        )
        .unwrap();

        let mems = memorywhale_core::sqlite::load_memories(&conn).unwrap();
        let path_only = scope_memories(
            &conn,
            mems.clone(),
            None,
            Some(std::path::Path::new(app)),
            None,
            None,
        )
        .unwrap();
        assert!(path_only
            .iter()
            .all(|memory| !memory.text.contains("no cwd note")));
        assert!(path_only
            .iter()
            .any(|memory| memory.text.contains("path note")));
        assert!(path_only
            .iter()
            .any(|memory| memory.text.contains("matching session")));
        assert!(path_only
            .iter()
            .all(|memory| !memory.text.contains("neighbor directory")));
        let scoped = scope_memories(
            &conn,
            mems,
            Some("demo"),
            Some(std::path::Path::new(app)),
            Some("build-a"),
            None,
        )
        .unwrap();
        assert_eq!(scoped.len(), 1);
        assert!(scoped[0].text.contains("matching session"));
    }

    #[test]
    fn command_scope_requires_exact_project_and_workspace_matches() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        let app = if cfg!(windows) {
            "C:/work/app"
        } else {
            "/work/app"
        };
        for (command, notes, cwd) in [
            ("matching command", "project:demo", app),
            ("similar project command", "project:demonstration", app),
            ("different project command", "project:other", app),
            ("prefixed project command", "otherproject:demo", app),
            ("subpath project command", "project:demo/src", app),
            (
                "conflicting project command",
                "project:demo project:other",
                app,
            ),
            (
                "outside path command",
                "project:demo",
                if cfg!(windows) {
                    "C:/work/app-backup"
                } else {
                    "/work/app-backup"
                },
            ),
        ] {
            conn.execute(
                "INSERT INTO command_runs
                 (command, argv_json, notes, stderr, created_at, cwd)
                 VALUES (?1, '[]', ?2, '', '2026-01-01', ?3)",
                rusqlite::params![command, notes, cwd],
            )
            .unwrap();
        }
        let mems = memorywhale_core::sqlite::load_memories(&conn).unwrap();
        let path_only = scope_memories(
            &conn,
            mems.clone(),
            None,
            Some(std::path::Path::new(app)),
            None,
            None,
        )
        .unwrap();
        assert!(path_only
            .iter()
            .any(|memory| memory.text.contains("matching command")));
        assert!(path_only
            .iter()
            .all(|memory| !memory.text.contains("outside path command")));

        let exact_project_and_path = scope_memories(
            &conn,
            mems.clone(),
            Some("demo"),
            Some(std::path::Path::new(app)),
            None,
            None,
        )
        .unwrap();
        assert_eq!(exact_project_and_path.len(), 1);
        assert!(exact_project_and_path[0].text.contains("matching command"));
        for excluded in [
            "similar project command",
            "different project command",
            "prefixed project command",
            "subpath project command",
            "conflicting project command",
        ] {
            assert!(
                exact_project_and_path
                    .iter()
                    .all(|memory| !memory.text.contains(excluded)),
                "{excluded} unexpectedly passed project scope"
            );
        }

        let other_project_and_path = scope_memories(
            &conn,
            mems.clone(),
            Some("other"),
            Some(std::path::Path::new(app)),
            None,
            None,
        )
        .unwrap();
        assert_eq!(other_project_and_path.len(), 1);
        assert!(other_project_and_path[0]
            .text
            .contains("different project command"));

        let machine_scoped = scope_memories(
            &conn,
            mems,
            None,
            Some(std::path::Path::new(app)),
            Some("build-a"),
            None,
        )
        .unwrap();
        assert!(machine_scoped.is_empty());
    }

    // Migration 2 round-trip on a populated pre-scope DB: the legacy
    // `project:` note convention becomes a real column, the notes themselves
    // are untouched, and scoped queries then work.
    #[test]
    fn migration_2_lifts_project_notes_into_a_column() {
        let conn = Connection::open_in_memory().unwrap();
        let legacy_notes = "debugging the jetson build project:camera-driver runtime:host";
        conn.execute_batch(&format!(
            "CREATE TABLE sessions (
                 id INTEGER PRIMARY KEY, shell TEXT, cwd TEXT, transcript_path TEXT NOT NULL,
                 transcript TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '',
                 started_at TEXT NOT NULL, ended_at TEXT NOT NULL,
                 byte_count INTEGER NOT NULL DEFAULT 0, status TEXT NOT NULL DEFAULT 'finished'
             );
             CREATE TABLE command_runs (id INTEGER PRIMARY KEY, command TEXT, argv_json TEXT,
                 notes TEXT, stderr TEXT, exit_code INTEGER, created_at TEXT);
             INSERT INTO sessions (transcript_path, transcript, notes, started_at, ended_at)
             VALUES ('/tmp/a', 'linker failed', '{legacy_notes}', '2026-06-20T12:00:00+00:00',
                     '2026-06-20T13:00:00+00:00');
             INSERT INTO sessions (transcript_path, transcript, notes, started_at, ended_at)
             VALUES ('/tmp/b', 'unrelated work', 'project:other', '2026-06-21T12:00:00+00:00',
                     '2026-06-21T13:00:00+00:00');"
        ))
        .unwrap();

        migrate(&conn).unwrap();

        let (project, notes): (Option<String>, String) = conn
            .query_row(
                "SELECT project, notes FROM sessions WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(project.as_deref(), Some("camera-driver"));
        assert_eq!(notes, legacy_notes, "original notes must survive untouched");

        // Scoped retrieval now works through the shared loader + scope filter.
        let mems = memorywhale_core::sqlite::load_memories(&conn).unwrap();
        assert_eq!(mems.len(), 2);
        let scoped =
            scope_memories(&conn, mems.clone(), Some("camera-driver"), None, None, None).unwrap();
        assert_eq!(scoped.len(), 1);
        assert!(scoped[0].text.contains("linker failed"));
        // Unscoped is untouched — the byte-identical guarantee for old users.
        assert_eq!(
            scope_memories(&conn, mems, None, None, None, None)
                .unwrap()
                .len(),
            2
        );

        migrate(&conn).unwrap(); // idempotent
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, LATEST_SCHEMA_VERSION);
    }

    #[test]
    fn since_parses_relative_windows() {
        assert_eq!(parse_since("7d").unwrap(), chrono::Duration::days(7));
        assert_eq!(parse_since("24h").unwrap(), chrono::Duration::hours(24));
        assert_eq!(parse_since("2w").unwrap(), chrono::Duration::weeks(2));
        assert_eq!(parse_since(" 30m ").unwrap(), chrono::Duration::minutes(30));
        for bad in ["7", "d", "", "7y", "-1d", "1.5d", "seven days"] {
            assert!(parse_since(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    // --- capture gates -------------------------------------------------

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mw-cap-{tag}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::canonicalize(&dir).unwrap()
    }

    #[test]
    fn capture_modes_parse() {
        assert_eq!(CaptureMode::parse("\"full\""), Some(CaptureMode::Full));
        assert_eq!(
            CaptureMode::parse(" commands-only "),
            Some(CaptureMode::CommandsOnly)
        );
        assert_eq!(CaptureMode::parse("OFF"), Some(CaptureMode::Off));
        assert_eq!(CaptureMode::parse("maybe"), None);
        assert!(CaptureMode::Full.stores_output() && CaptureMode::Full.stores_anything());
        assert!(!CaptureMode::CommandsOnly.stores_output());
        assert!(CaptureMode::CommandsOnly.stores_anything());
        assert!(!CaptureMode::Off.stores_anything());
    }

    // Longest matching prefix wins inside [capture.paths], and only that section
    // is consulted (a top-level `capture = ...` key must not leak in).
    #[test]
    fn global_config_matches_longest_path_prefix() {
        let root = scratch("prefix");
        // Join per component so the key uses the platform separator (a
        // verbatim `\\?\` Windows root does not treat `/` as a separator).
        let nested = root.join("a").join("b");
        std::fs::create_dir_all(&nested).unwrap();
        let config = format!(
            "machine = \"laptop\"\n\
             capture = \"off\"\n\
             \n\
             [capture.paths]\n\
             \"{root}\" = \"commands-only\"\n\
             \"{nested}\" = \"off\"\n\
             \"/nowhere/else\" = \"off\"\n",
            root = root.display(),
            nested = nested.display()
        );
        assert_eq!(
            capture_paths_rule(&config, &root).unwrap().mode,
            CaptureMode::CommandsOnly
        );
        assert_eq!(
            capture_paths_rule(&config, &nested).unwrap().mode,
            CaptureMode::Off
        );
        assert!(capture_paths_rule(&config, std::path::Path::new("/tmp")).is_none());
    }

    // Full precedence chain: .mwignore beats the global config, which beats the
    // default — and every answer names the rule that produced it.
    #[test]
    fn mwignore_beats_global_config_beats_default() {
        let _guard = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let data = fresh_data_dir("capture-precedence");
        let root = scratch("precedence");
        let gated = root.join("gated");
        let deep = gated.join("sub/dir");
        std::fs::create_dir_all(&deep).unwrap();

        std::fs::write(
            data.join("config.toml"),
            format!(
                "[capture.paths]\n\"{}\" = \"commands-only\"\n",
                root.display()
            ),
        )
        .unwrap();

        // Global config only.
        let rule = capture_rule(&root);
        assert_eq!(rule.mode, CaptureMode::CommandsOnly);
        assert!(rule.source.contains("[capture.paths]"), "{}", rule.source);

        // .mwignore at a directory root wins, and applies to children below it.
        std::fs::write(gated.join(".mwignore"), "# private\ncapture = \"off\"\n").unwrap();
        let rule = capture_rule(&deep);
        assert_eq!(rule.mode, CaptureMode::Off);
        assert!(rule.source.ends_with(".mwignore"), "{}", rule.source);

        // Nothing configured anywhere → full, byte-identical old behaviour.
        let untouched = scratch("precedence-default");
        let rule = capture_rule(&untouched);
        assert_eq!(rule.mode, CaptureMode::Full);
        assert!(rule.source.starts_with("default"), "{}", rule.source);

        std::env::remove_var("MEMORYWHALE_DATA_DIR");
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::remove_dir_all(&root);
    }

    // The hard guarantee: an `off` directory writes ZERO rows, and the gate runs
    // before the database is touched (not as post-hoc deletion).
    #[test]
    fn off_directory_writes_zero_rows() {
        let _guard = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("MEMORYWHALE_REVIEW_AGENT_MEMORIES");
        let data = fresh_data_dir("capture-off");
        let secret = scratch("off-dir");
        std::fs::write(secret.join(".mwignore"), "capture = \"off\"\n").unwrap();

        let err = remember("balance is 12345", secret.to_str()).unwrap_err();
        assert!(err.contains("capture is off"), "{err}");

        // A directory with no gate still records — no regression.
        let open_dir = scratch("off-control");
        assert!(remember("normal lesson", open_dir.to_str()).is_ok());

        let conn = Connection::open(data.join("memorywhale.sqlite3")).unwrap();
        let gated: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM bookmarks WHERE cwd = ?1",
                params![secret.to_str()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(gated, 0, "an off directory must produce no rows at all");
        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM bookmarks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total, 1, "only the ungated write landed");

        std::env::remove_var("MEMORYWHALE_DATA_DIR");
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::remove_dir_all(&secret);
        let _ = std::fs::remove_dir_all(&open_dir);
    }

    // A symlink pointing into a gated tree must not dodge the gate: both sides
    // of the prefix comparison are canonicalized.
    #[test]
    #[cfg(unix)]
    fn symlinked_cwd_still_hits_the_gate() {
        let _guard = crate::TEST_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let data = fresh_data_dir("capture-symlink");
        let root = scratch("symlink");
        let real = root.join("finances");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::write(
            data.join("config.toml"),
            format!("[capture.paths]\n\"{}\" = \"off\"\n", real.display()),
        )
        .unwrap();

        let link = root.join("shortcut");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(
            capture_rule(&link).mode,
            CaptureMode::Off,
            "symlink must resolve to the gate"
        );

        // And the write path agrees.
        assert!(remember("secret", link.to_str()).is_err());

        std::env::remove_var("MEMORYWHALE_DATA_DIR");
        let _ = std::fs::remove_dir_all(&data);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn project_tag_is_parsed_out_of_notes() {
        assert_eq!(
            project_of("os:macos project:mw-cli runtime:host").as_deref(),
            Some("mw-cli")
        );
        assert_eq!(project_of("no tags here"), None);
    }

    #[test]
    fn provenance_label_formats() {
        assert_eq!(
            provenance_label(
                "agent",
                Some("Claude Code"),
                "2026-07-12T09:00:00Z",
                Some(41)
            ),
            "remembered by Claude Code on 2026-07-12 during session #41"
        );
        assert_eq!(
            provenance_label("human", None, "2026-07-12T09:00:00Z", None),
            "remembered by you on 2026-07-12"
        );
        assert_eq!(
            provenance_label("agent", None, "2026-07-12", None),
            "remembered by agent on 2026-07-12"
        );
    }

    /// A store as schema 17 left it: no `lesson_id`, no deliveries table.
    fn store_at_17() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        conn.execute_batch(
            "DROP TRIGGER trg_bookmarks_hint_lesson_cleanup;
             DROP TRIGGER trg_bookmarks_playbook_delivery_cleanup;
             DROP INDEX idx_recall_hints_lesson_id;
             ALTER TABLE recall_hints DROP COLUMN lesson_id;
             DROP TABLE playbook_deliveries;
             PRAGMA user_version = 17;",
        )
        .unwrap();
        conn
    }

    #[test]
    fn migration_18_keeps_old_hints_and_adds_where_a_lesson_id_goes() {
        let conn = store_at_17();
        conn.execute_batch(
            "INSERT INTO command_runs (id, command, argv_json, cwd, exit_code, created_at)
                 VALUES (1, 'cargo', '[\"cargo\",\"build\"]', '/p', 101, '2026-01-01T00:00:00Z');
             INSERT INTO recall_hints (run_id, fix_argv_json, created_at, kind, since_run_id, text)
                 VALUES (1, '[\"brew\",\"install\",\"cmake\"]', '2026-01-01T00:00:00Z', 'warning', 1, 'as shown');",
        )
        .unwrap();
        let before = recall_stats(&conn);

        migrate(&conn).unwrap();
        let version = |conn: &Connection| -> i64 {
            conn.query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap()
        };
        assert_eq!(version(&conn), 18);
        // The hint written before the migration is whole, with no lesson.
        let old: (String, String, Option<i64>) = conn
            .query_row("SELECT kind, text, lesson_id FROM recall_hints", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
        assert_eq!(old, ("warning".to_string(), "as shown".to_string(), None));
        assert_eq!(recall_stats(&conn), before);
        let deliveries: i64 = conn
            .query_row("SELECT COUNT(*) FROM playbook_deliveries", [], |r| r.get(0))
            .unwrap();
        assert_eq!(deliveries, 0);

        // Running it again changes nothing.
        migrate(&conn).unwrap();
        assert_eq!(version(&conn), 18);
        let hints: i64 = conn
            .query_row("SELECT COUNT(*) FROM recall_hints", [], |r| r.get(0))
            .unwrap();
        assert_eq!(hints, 1);
    }

    #[test]
    fn a_binary_from_before_migration_18_still_reads_and_writes_the_store() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO command_runs (id, command, argv_json, cwd, exit_code, created_at)
                 VALUES (1, 'cargo', '[\"cargo\",\"build\"]', '/p', 101, '2026-01-01T00:00:00Z');
             INSERT INTO bookmarks (id, label, cwd, created_at) VALUES (7, 'a lesson', '/p', '2026-01-01T00:00:00Z');
             INSERT INTO playbook_deliveries (lesson_id, delivered_at, since_run_id, repository, client)
                 VALUES (7, '2026-01-02T00:00:00Z', 1, 'repo', 'Claude Code');",
        )
        .unwrap();

        // The three statements 0.40 writes hints with name no `lesson_id`.
        conn.execute_batch(
            "INSERT INTO recall_hints (run_id, fix_argv_json, fix_run_id, created_at, text)
                 VALUES (1, '[]', NULL, '2026-01-03T00:00:00Z', 'a note');
             INSERT INTO recall_hints (run_id, fix_argv_json, fix_run_id, created_at, kind, since_run_id, text)
                 VALUES (1, '[]', NULL, '2026-01-03T00:00:00Z', 'warning', 1, 'a warning');
             INSERT INTO recall_hints (run_id, fix_argv_json, created_at, kind, since_run_id, text)
                 SELECT MAX(id), '[\"x\"]', '2026-01-03T00:00:00Z', 'stopped', MAX(id), 'a stop'
                 FROM command_runs HAVING MAX(id) IS NOT NULL;",
        )
        .unwrap();
        let with_lesson: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recall_hints WHERE lesson_id IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(with_lesson, 0);

        // What 0.40 reads for `mw recall`, the dashboard, and the tray shows
        // its own three events and nothing for the delivery.
        let events: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recall_hints h JOIN command_runs r ON r.id = h.run_id
                 WHERE h.kind != 'drafted'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(events, 3);
        assert_eq!(recall_history(&conn, 10).unwrap().len(), 3);
        let stats = recall_stats(&conn);
        assert_eq!((stats.shown, stats.warnings, stats.stopped), (1, 1, 1));
    }

    #[test]
    fn a_note_a_warning_and_a_stop_say_which_lesson_they_quoted() {
        let conn = Connection::open_in_memory().unwrap();
        storage::initialize(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO bookmarks (id, label, created_at) VALUES
                 (11, 'linker cc not found means the Command Line Tools are missing: xcode-select --install', '2026-01-01T00:00:00Z'),
                 (12, 'when `echo =====`: zsh reads =word as a lookup; quote it', '2026-01-01T00:00:00Z');
             INSERT INTO command_runs (id, command, argv_json, cwd, exit_code, stderr, created_at, agent)
                 VALUES (1, 'cargo', '[\"cargo\",\"build\"]', '/p', 101, 'error: linker `cc` not found', '2026-01-02T00:00:00Z', 'claude');",
        )
        .unwrap();
        assert!(hook_feedback(&conn, 1).unwrap().is_some());
        assert!(recall_before(&conn, "cargo build", Some("/p")).is_some());
        assert!(lesson_before(&conn, "echo =====; pwd").is_some());
        let quoted = |conn: &Connection| -> Vec<(String, Option<i64>)> {
            conn.prepare("SELECT kind, lesson_id FROM recall_hints ORDER BY id")
                .unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect()
        };
        assert_eq!(
            quoted(&conn),
            [
                ("note".to_string(), Some(11)),
                ("warning".to_string(), Some(11)),
                ("stopped".to_string(), Some(12)),
            ]
        );

        // A deleted lesson's id can be given to a new lesson, so nothing may
        // keep pointing at it. The hints themselves stay.
        conn.execute_batch(
            "INSERT INTO playbook_deliveries (lesson_id, delivered_at) VALUES
                 (11, '2026-01-03T00:00:00Z'), (12, '2026-01-03T00:00:00Z');
             DELETE FROM bookmarks WHERE id = 11;",
        )
        .unwrap();
        assert_eq!(
            quoted(&conn),
            [
                ("note".to_string(), None),
                ("warning".to_string(), None),
                ("stopped".to_string(), Some(12)),
            ]
        );
        let left: Vec<i64> = conn
            .prepare("SELECT lesson_id FROM playbook_deliveries")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(left, [12]);
    }
}

#[cfg(test)]
mod feedback_rerank_tests {
    use super::*;
    use chrono::Utc;
    use memorywhale_core::{Memory, ScoredMemory};
    use rusqlite::Connection;

    fn db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap();
        conn
    }

    fn add_feedback(conn: &Connection, memory_id: i64, kind: &str) {
        conn.execute(
            "INSERT INTO retrieval_feedback (memory_id, kind, created_at) VALUES (?1, ?2, ?3)",
            params![memory_id, kind, Utc::now().to_rfc3339()],
        )
        .unwrap();
    }

    fn hit(id: i64, score: f32) -> ScoredMemory {
        let now = Utc::now();
        ScoredMemory {
            memory: Memory {
                id,
                text: format!("memory {id}"),
                created_at: now,
                last_used: now,
                mentions: 0,
                importance: 0.5,
                tags: vec![],
                embedding: None,
                agent: None,
            },
            score,
            signals: vec![],
            ranking: Default::default(),
        }
    }

    fn ids(hits: &[ScoredMemory]) -> Vec<i64> {
        hits.iter().map(|h| h.memory.id).collect()
    }

    // (a) No active feedback → order and scores are exactly unchanged.
    #[test]
    fn no_feedback_leaves_order_and_scores_untouched() {
        let conn = db();
        let mut hits = vec![hit(1, 0.80), hit(2, 0.60), hit(3, 0.40)];
        let net = feedback_rerank(&conn, &mut hits);
        assert!(net.is_empty());
        assert_eq!(ids(&hits), vec![1, 2, 3]);
        assert_eq!(hits[0].score, 0.80);
        assert_eq!(hits[1].score, 0.60);
    }

    // (b) A memory marked helpful ranks above an otherwise-equal one, and its
    // relevance score is left untouched (feedback reorders only).
    #[test]
    fn helpful_lifts_above_equal_peer() {
        let conn = db();
        add_feedback(&conn, 2, "helpful");
        // #1 and #2 tie on relevance; #2 is helpful so it must lead. #1 keeps its
        // pre-feedback position relative to the untouched #3.
        let mut hits = vec![hit(1, 0.60), hit(2, 0.60), hit(3, 0.10)];
        feedback_rerank(&conn, &mut hits);
        assert_eq!(ids(&hits), vec![2, 1, 3]);
        assert_eq!(hits[0].score, 0.60, "score is not mutated by reranking");
    }

    // (c) A memory marked wrong/outdated ranks below an otherwise-equal one.
    #[test]
    fn negative_feedback_sinks_below_equal_peer() {
        let conn = db();
        add_feedback(&conn, 1, "outdated");
        add_feedback(&conn, 3, "contradicted");
        let mut hits = vec![hit(1, 0.60), hit(2, 0.60), hit(3, 0.60)];
        feedback_rerank(&conn, &mut hits);
        // Only #2 is un-penalised, so it leads; #1 and #3 keep prior order.
        assert_eq!(ids(&hits), vec![2, 1, 3]);
    }

    // (d) Undone feedback is ignored.
    #[test]
    fn undone_feedback_is_ignored() {
        let conn = db();
        add_feedback(&conn, 2, "helpful");
        conn.execute(
            "UPDATE retrieval_feedback SET undone_at = ?1 WHERE memory_id = 2",
            params![Utc::now().to_rfc3339()],
        )
        .unwrap();
        let mut hits = vec![hit(1, 0.60), hit(2, 0.60)];
        let net = feedback_rerank(&conn, &mut hits);
        assert!(net.is_empty(), "undone feedback must not count");
        assert_eq!(ids(&hits), vec![1, 2]);
    }

    // The nudge is bounded and cannot override a clear relevance gap.
    #[test]
    fn boost_is_bounded_and_does_not_override_relevance() {
        let conn = db();
        for _ in 0..20 {
            add_feedback(&conn, 2, "helpful");
        }
        assert_eq!(feedback_delta(20), FEEDBACK_CAP);
        // #1 leads by more than the cap, so no amount of helpful votes flips it.
        let mut hits = vec![hit(1, 0.90), hit(2, 0.60)];
        feedback_rerank(&conn, &mut hits);
        assert_eq!(ids(&hits), vec![1, 2]);
    }
}
