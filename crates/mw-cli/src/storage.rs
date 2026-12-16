//! Canonical SQLite connection and schema ownership for every CLI surface.

use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// Open MemoryWhale's default database and bring it to the current schema.
pub fn open() -> Result<Connection, String> {
    open_path(&crate::database_path()?)
}

/// Open a database at an explicit path and bring it to the current schema.
pub fn open_path(path: &Path) -> Result<Connection, String> {
    let conn =
        Connection::open(path).map_err(|e| format!("failed to open {}: {e}", path.display()))?;
    initialize(&conn)?;
    Ok(conn)
}

pub fn open_read_only(path: &Path) -> Result<Connection, String> {
    if !path.is_file() {
        return Err(format!("database does not exist: {}", path.display()));
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("failed to open read-only database {}: {e}", path.display()))?;
    conn.pragma_update(None, "query_only", true)
        .map_err(|e| format!("failed to configure read-only database: {e}"))?;
    crate::register_sql_functions(&conn)?;
    Ok(conn)
}

pub fn open_immutable(path: &Path) -> Result<Connection, String> {
    if !path.is_file() {
        return Err(format!("database does not exist: {}", path.display()));
    }
    let uri = format!("file:{}?immutable=1", sqlite_uri_path(path));
    let conn = Connection::open_with_flags(
        &uri,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(|e| format!("failed to open immutable database {}: {e}", path.display()))?;
    conn.pragma_update(None, "query_only", true)
        .map_err(|e| format!("failed to configure immutable database: {e}"))?;
    crate::register_sql_functions(&conn)?;
    Ok(conn)
}

/// Open a database without ever causing SQLite to create or update files.
///
/// Immutable mode is ideal for a quiescent database, but intentionally ignores
/// WAL frames.  If a writer has committed rows into an active WAL, use a
/// normal read-only connection so SQLite can read the WAL and shared-memory
/// index without granting write access.
pub fn open_read_only_snapshot(path: &Path) -> Result<Connection, String> {
    if !path.is_file() {
        return Err(format!("database does not exist: {}", path.display()));
    }
    let mut wal = path.as_os_str().to_os_string();
    wal.push("-wal");
    let mut shm = path.as_os_str().to_os_string();
    shm.push("-shm");
    if Path::new(&wal).exists() || Path::new(&shm).exists() {
        open_read_only(path)
    } else {
        open_immutable(path)
    }
}

fn sqlite_uri_path(path: &Path) -> String {
    path.to_string_lossy()
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Apply the connection policy and canonical base schema, then run migrations.
///
/// Keeping the complete latest shape here lets every binary safely open either
/// a fresh database or one created by an older MemoryWhale release.
pub fn initialize(conn: &Connection) -> Result<(), String> {
    crate::register_sql_functions(conn)?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;
        PRAGMA busy_timeout = 3000;

        CREATE TABLE IF NOT EXISTS sessions (
            id INTEGER PRIMARY KEY,
            shell TEXT,
            cwd TEXT,
            transcript_path TEXT NOT NULL DEFAULT '',
            transcript TEXT NOT NULL DEFAULT '',
            notes TEXT NOT NULL DEFAULT '',
            started_at TEXT NOT NULL DEFAULT '',
            ended_at TEXT NOT NULL DEFAULT '',
            byte_count INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'finished',
            project TEXT,
            machine TEXT,
            repository_id TEXT,
            repository_name TEXT,
            worktree_root TEXT
        );

        CREATE TABLE IF NOT EXISTS command_runs (
            id INTEGER PRIMARY KEY,
            command TEXT NOT NULL,
            argv_json TEXT NOT NULL,
            cwd TEXT,
            exit_code INTEGER,
            stdout TEXT NOT NULL DEFAULT '',
            stderr TEXT NOT NULL DEFAULT '',
            notes TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            agent TEXT,
            capture_kind TEXT NOT NULL DEFAULT 'full',
            error_fingerprint TEXT,
            repository_id TEXT,
            repository_name TEXT,
            worktree_root TEXT
        );

        CREATE TABLE IF NOT EXISTS command_arguments (
            id INTEGER PRIMARY KEY,
            command_run_id INTEGER NOT NULL,
            position INTEGER NOT NULL,
            value TEXT NOT NULL,
            FOREIGN KEY(command_run_id) REFERENCES command_runs(id) ON DELETE CASCADE
        );

        CREATE TABLE IF NOT EXISTS command_recipes (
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

        CREATE TABLE IF NOT EXISTS bookmarks (
            id INTEGER PRIMARY KEY,
            label TEXT NOT NULL,
            cwd TEXT,
            created_at TEXT NOT NULL,
            command_run_id INTEGER,
            session_id INTEGER,
            author_kind TEXT NOT NULL DEFAULT 'human',
            author_name TEXT,
            source_session_id INTEGER,
            approved INTEGER NOT NULL DEFAULT 1
        );

        CREATE TABLE IF NOT EXISTS contradiction_flags (
            id INTEGER PRIMARY KEY, left_memory_id INTEGER NOT NULL,
            right_memory_id INTEGER NOT NULL, score REAL NOT NULL,
            reason TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'pending',
            created_at TEXT NOT NULL, reviewed_at TEXT
        );
        CREATE UNIQUE INDEX IF NOT EXISTS idx_contradiction_flags_pair
            ON contradiction_flags(left_memory_id, right_memory_id);

        CREATE TABLE IF NOT EXISTS screenshots (
            id INTEGER PRIMARY KEY,
            command_run_id INTEGER,
            file_path TEXT NOT NULL,
            cwd TEXT,
            notes TEXT NOT NULL DEFAULT '',
            captured_at TEXT NOT NULL,
            FOREIGN KEY(command_run_id) REFERENCES command_runs(id) ON DELETE SET NULL
        );

        -- Conversation turns from duplex wrappers such as Delphin (`mw turns`).
        CREATE TABLE IF NOT EXISTS agent_turns (
            id INTEGER PRIMARY KEY,
            session_id TEXT NOT NULL,
            ts TEXT NOT NULL,
            direction TEXT NOT NULL,
            verdict TEXT,
            text TEXT NOT NULL,
            cwd TEXT,
            turn_group_id INTEGER
        );
        ",
    )
    .map_err(|e| format!("failed to initialize database: {e}"))?;
    // The desktop app creates agent_turns without the grouping column.
    crate::add_column_if_missing(conn, "agent_turns", "turn_group_id", "INTEGER")?;
    crate::migrate(conn)?;
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sessions_started_at ON sessions(started_at);
         CREATE INDEX IF NOT EXISTS idx_sessions_repository_id ON sessions(repository_id);
         CREATE INDEX IF NOT EXISTS idx_sessions_worktree_root ON sessions(worktree_root);
         CREATE INDEX IF NOT EXISTS idx_command_runs_command ON command_runs(command);
         CREATE INDEX IF NOT EXISTS idx_command_runs_exit_code ON command_runs(exit_code);
         CREATE INDEX IF NOT EXISTS idx_command_runs_fingerprint ON command_runs(error_fingerprint);
         CREATE INDEX IF NOT EXISTS idx_command_runs_repository_id ON command_runs(repository_id);
         CREATE INDEX IF NOT EXISTS idx_command_runs_worktree_root ON command_runs(worktree_root);
         CREATE INDEX IF NOT EXISTS idx_command_arguments_value ON command_arguments(value);
         CREATE INDEX IF NOT EXISTS idx_bookmarks_created_at ON bookmarks(created_at);
         CREATE INDEX IF NOT EXISTS idx_screenshots_command_run_id ON screenshots(command_run_id);
         CREATE INDEX IF NOT EXISTS idx_screenshots_captured_at ON screenshots(captured_at);
         CREATE INDEX IF NOT EXISTS idx_agent_turns_session ON agent_turns(session_id);",
    )
    .map_err(|e| format!("failed to initialize database indexes: {e}"))?;

    // Sweep TTL-expired notes on every open so retrieval stops surfacing them
    // (their rows are preserved). Best-effort — never fails an open.
    crate::expire_due_notes(conn, &chrono::Utc::now().to_rfc3339());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn v0_6_2_database_upgrades_without_data_loss() {
        let conn = Connection::open_in_memory().unwrap();
        let project = if cfg!(windows) {
            "C:/work/project"
        } else {
            "/work/project"
        };
        conn.execute_batch(&format!(
            "
            CREATE TABLE sessions (
                id INTEGER PRIMARY KEY,
                shell TEXT,
                cwd TEXT,
                transcript_path TEXT NOT NULL DEFAULT '',
                transcript TEXT NOT NULL DEFAULT '',
                notes TEXT NOT NULL DEFAULT '',
                started_at TEXT NOT NULL DEFAULT '',
                ended_at TEXT NOT NULL DEFAULT '',
                byte_count INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'finished',
                project TEXT,
                machine TEXT
            );
            CREATE TABLE command_runs (
                id INTEGER PRIMARY KEY,
                command TEXT NOT NULL,
                argv_json TEXT NOT NULL,
                cwd TEXT,
                exit_code INTEGER,
                stdout TEXT NOT NULL DEFAULT '',
                stderr TEXT NOT NULL DEFAULT '',
                notes TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL,
                capture_kind TEXT NOT NULL DEFAULT 'full',
                error_fingerprint TEXT
            );
            CREATE TABLE command_arguments (
                id INTEGER PRIMARY KEY,
                command_run_id INTEGER NOT NULL,
                position INTEGER NOT NULL,
                value TEXT NOT NULL,
                FOREIGN KEY(command_run_id) REFERENCES command_runs(id) ON DELETE CASCADE
            );
            CREATE TABLE bookmarks (
                id INTEGER PRIMARY KEY,
                label TEXT NOT NULL,
                cwd TEXT,
                created_at TEXT NOT NULL,
                command_run_id INTEGER,
                session_id INTEGER,
                author_kind TEXT NOT NULL DEFAULT 'human',
                author_name TEXT,
                source_session_id INTEGER,
                approved INTEGER NOT NULL DEFAULT 1
            );
            CREATE TABLE screenshots (
                id INTEGER PRIMARY KEY,
                command_run_id INTEGER,
                file_path TEXT NOT NULL,
                cwd TEXT,
                notes TEXT NOT NULL DEFAULT '',
                captured_at TEXT NOT NULL,
                FOREIGN KEY(command_run_id) REFERENCES command_runs(id) ON DELETE SET NULL
            );
            CREATE TABLE mempalace_sync (
                mw_id INTEGER PRIMARY KEY,
                wing TEXT NOT NULL,
                drawer_id TEXT NOT NULL,
                content_hash TEXT NOT NULL,
                synced_at TEXT NOT NULL
            );

            INSERT INTO sessions
                (id, shell, cwd, transcript_path, transcript, notes, started_at,
                 ended_at, byte_count, status, project, machine)
            VALUES
                (11, 'zsh', '{project}', '/tmp/session.log',
                 'cargo test failed, then passed', 'project:upgrade-test',
                 '2026-07-20T10:00:00Z', '2026-07-20T10:05:00Z', 30,
                 'finished', 'upgrade-test', 'laptop');
            INSERT INTO command_runs
                (id, command, argv_json, cwd, exit_code, stdout, stderr, notes,
                 created_at, capture_kind, error_fingerprint)
            VALUES
                (12, 'cargo', '[\"cargo\",\"test\"]', '{project}', 1, '',
                 'linker failed', 'before upgrade',
                 '2026-07-20T10:01:00Z', 'full', 'linker-fingerprint');
            INSERT INTO command_arguments
                (id, command_run_id, position, value)
            VALUES (13, 12, 0, 'test');
            INSERT INTO bookmarks
                (id, label, cwd, created_at, command_run_id, session_id,
                 author_kind, author_name, source_session_id, approved)
            VALUES
                (14, 'install the linker before building', '{project}',
                 '2026-07-20T10:02:00Z', 12, 11, 'human', NULL, NULL, 1);
            INSERT INTO screenshots
                (id, command_run_id, file_path, cwd, notes, captured_at)
            VALUES
                (15, 12, '/tmp/failure.png', '{project}', 'failure state',
                 '2026-07-20T10:03:00Z');
            INSERT INTO mempalace_sync
                (mw_id, wing, drawer_id, content_hash, synced_at)
            VALUES
                (16, 'terminal', 'drawer-16', 'abc123',
                 '2026-07-20T10:04:00Z');
            PRAGMA user_version = 5;
            ",
        ))
        .unwrap();

        initialize(&conn).unwrap();

        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            crate::LATEST_SCHEMA_VERSION
        );
        let lifecycle: (String, Option<i64>) = conn
            .query_row(
                "SELECT status, superseded_by_id FROM bookmarks WHERE id = 14",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(lifecycle, ("active".to_string(), None));
        let legacy_agent: Option<String> = conn
            .query_row("SELECT agent FROM command_runs WHERE id = 12", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert!(
            legacy_agent.is_none(),
            "upgraded rows preserve NULL agent provenance"
        );

        for (table, expected) in [
            ("sessions", 1_i64),
            ("command_runs", 1),
            ("command_arguments", 1),
            ("bookmarks", 1),
            ("screenshots", 1),
            ("mempalace_sync", 1),
        ] {
            let count: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(count, expected, "{table} rows changed during upgrade");
        }

        let memories = memorywhale_core::sqlite::load_memories(&conn).unwrap();
        assert!(
            memories
                .iter()
                .any(|memory| memory.text.contains("install the linker")),
            "the released bookmark remains retrievable after migration"
        );
        assert!(
            memories
                .iter()
                .any(|memory| memory.text.contains("linker failed")),
            "the released command failure remains retrievable after migration"
        );
        let scoped =
            crate::scope_memories(&conn, memories, None, Some(Path::new(project)), None, None)
                .unwrap();
        assert_eq!(
            scoped.len(),
            3,
            "legacy session, command, and bookmark rows remain workspace-searchable"
        );

        initialize(&conn).unwrap();
        let bookmark_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM bookmarks", [], |row| row.get(0))
            .unwrap();
        assert_eq!(bookmark_count, 1, "reopening the upgraded DB is idempotent");
    }

    #[test]
    fn fresh_database_has_the_canonical_schema_and_connection_policy() {
        let conn = Connection::open_in_memory().unwrap();
        initialize(&conn).unwrap();

        for table in [
            "sessions",
            "command_runs",
            "command_arguments",
            "bookmarks",
            "screenshots",
            "mempalace_sync",
            "command_recipes",
            "command_recipe_sources",
        ] {
            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(exists, 1, "missing canonical table {table}");
        }
        assert_eq!(
            conn.query_row("PRAGMA foreign_keys", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            conn.query_row("PRAGMA busy_timeout", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            3000
        );
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            crate::LATEST_SCHEMA_VERSION
        );
        for table in ["sessions", "command_runs"] {
            for column in ["repository_id", "repository_name", "worktree_root"] {
                let exists: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2",
                        [table, column],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(exists, 1, "missing {table}.{column}");
            }
        }
        let agent_decl: (String, String, i64) = conn
            .query_row(
                "SELECT name, type, \"notnull\" FROM pragma_table_info('command_runs')
                 WHERE name = 'agent'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(agent_decl, ("agent".to_string(), "TEXT".to_string(), 0));
    }

    #[test]
    fn legacy_partial_database_converges_without_losing_rows() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE command_runs (
                id INTEGER PRIMARY KEY, command TEXT NOT NULL, argv_json TEXT NOT NULL,
                cwd TEXT, exit_code INTEGER, stdout TEXT NOT NULL DEFAULT '',
                stderr TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
             );
             INSERT INTO command_runs (command, argv_json, created_at)
             VALUES ('cargo', '[\"cargo\",\"test\"]', '2026-07-01T00:00:00Z');",
        )
        .unwrap();

        initialize(&conn).unwrap();
        let command: String = conn
            .query_row("SELECT command FROM command_runs WHERE id = 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(command, "cargo");
        let capture_kind: String = conn
            .query_row(
                "SELECT capture_kind FROM command_runs WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(capture_kind, "full");
        let agent: Option<String> = conn
            .query_row("SELECT agent FROM command_runs WHERE id = 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(agent.is_none(), "legacy command rows default to NULL agent");
    }

    #[test]
    fn read_only_snapshot_sees_committed_rows_in_active_wal() {
        let path = std::env::temp_dir().join(format!(
            "memorywhale-wal-test-{}-{}.sqlite3",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let writer = Connection::open(&path).unwrap();
        writer.pragma_update(None, "journal_mode", "WAL").unwrap();
        writer
            .execute("CREATE TABLE rows (value TEXT NOT NULL)", [])
            .unwrap();
        writer
            .execute("INSERT INTO rows VALUES ('committed')", [])
            .unwrap();
        assert!(path.with_extension("sqlite3-wal").exists());

        let reader = open_read_only_snapshot(&path).unwrap();
        let value: String = reader
            .query_row("SELECT value FROM rows", [], |row| row.get(0))
            .unwrap();
        assert_eq!(value, "committed");
        drop(reader);
        drop(writer);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
    }
}
