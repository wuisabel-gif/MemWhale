//! Integration tests for `mw export` project scoping and SQLite snapshot integrity.
//! Cross-platform (no shell shims or Unix-only APIs).

use rusqlite::{params, Connection};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct TempStore {
    root: PathBuf,
}

impl TempStore {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("mw-export-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn mw(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_mw"))
            .args(args)
            .env("MEMORYWHALE_DATA_DIR", &self.root)
            .output()
            .unwrap()
    }

    fn db_path(&self) -> PathBuf {
        self.root.join("memorywhale.sqlite3")
    }

    fn exports_dir(&self) -> PathBuf {
        self.root.join("exports")
    }
}

impl Drop for TempStore {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn find_only_bundle(exports_dir: &Path) -> PathBuf {
    let mut entries: Vec<PathBuf> = fs::read_dir(exports_dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(
        entries.len(),
        1,
        "expected 1 bundle in {exports_dir:?}: {entries:?}"
    );
    entries.pop().unwrap()
}

fn seed_store(store: &TempStore) {
    // Initialize schema with the crate's real storage helper (WAL + LATEST_SCHEMA_VERSION).
    let conn = memorywhale_cli::storage::open_path(&store.db_path()).unwrap();
    conn.execute(
        "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stdout, stderr, notes, created_at)
         VALUES (?1, ?2, ?3, 0, ?4, '', ?5, ?6)",
        params![
            "echo app",
            "[\"echo\",\"app\"]",
            "/work",
            "APP_ONLY_SENTINEL",
            "project:app valid command",
            "2026-12-29T01:00:00Z"
        ],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stdout, stderr, notes, created_at)
         VALUES (?1, ?2, ?3, 0, ?4, '', ?5, ?6)",
        params![
            "echo apple",
            "[\"echo\",\"apple\"]",
            "/work",
            "APPLE_SECRET_SENTINEL",
            "project:apple prefix sibling",
            "2026-12-29T01:01:00Z"
        ],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stdout, stderr, notes, created_at)
         VALUES (?1, ?2, ?3, 0, ?4, '', ?5, ?6)",
        params![
            "echo both",
            "[\"echo\",\"both\"]",
            "/work",
            "CONFLICT_SECRET_SENTINEL",
            "project:app project:other conflicting tags",
            "2026-12-29T01:02:00Z"
        ],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stdout, stderr, notes, created_at)
         VALUES (?1, ?2, ?3, 0, ?4, '', ?5, ?6)",
        params![
            "echo untagged",
            "[\"echo\",\"untagged\"]",
            "/work",
            "UNTAGGED_SECRET_SENTINEL",
            "personal note without project tag",
            "2026-12-29T01:03:00Z"
        ],
    )
    .unwrap();

    conn.execute(
        "INSERT INTO sessions (cwd, transcript_path, transcript, notes, started_at, ended_at, byte_count, status, project)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'closed', ?8)",
        params![
            "/work",
            "/tmp/app.log",
            "APP_SESSION_SENTINEL",
            "session notes without tag",
            "2026-12-29T01:00:00Z",
            "2026-12-29T01:05:00Z",
            20,
            "app"
        ],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO sessions (cwd, transcript_path, transcript, notes, started_at, ended_at, byte_count, status, project)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'closed', ?8)",
        params![
            "/work",
            "/tmp/other.log",
            "OTHER_SESSION_SECRET",
            "project:other session",
            "2026-12-29T01:06:00Z",
            "2026-12-29T01:07:00Z",
            20,
            "other"
        ],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO sessions (cwd, transcript_path, transcript, notes, started_at, ended_at, byte_count, status, project)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'closed', ?8)",
        params![
            "/work",
            "/tmp/conflict.log",
            "CONFLICT_SESSION_SECRET",
            "project:other conflicting note on app session",
            "2026-12-29T01:08:00Z",
            "2026-12-29T01:09:00Z",
            23,
            "app"
        ],
    )
    .unwrap();
}

#[test]
fn export_project_filters_markdown_json_transcripts_and_sqlite_copy() {
    let store = TempStore::new("project-scope");
    seed_store(&store);

    let out = store.mw(&["export", "project:app"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let bundle = find_only_bundle(&store.exports_dir());
    let md = fs::read_to_string(bundle.join("memory.md")).unwrap();
    let json_text = fs::read_to_string(bundle.join("memory.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&json_text).unwrap();

    assert!(md.contains("APP_ONLY_SENTINEL"), "{md}");
    assert!(md.contains("Session #1"), "{md}");
    for secret in [
        "APPLE_SECRET_SENTINEL",
        "CONFLICT_SECRET_SENTINEL",
        "UNTAGGED_SECRET_SENTINEL",
        "OTHER_SESSION_SECRET",
        "CONFLICT_SESSION_SECRET",
    ] {
        assert!(!md.contains(secret), "leaked {secret} in memory.md:\n{md}");
        assert!(
            !json_text.contains(secret),
            "leaked {secret} in memory.json:\n{json_text}"
        );
    }
    assert_eq!(json["project"], "project:app");
    assert_eq!(json["commands"].as_array().unwrap().len(), 1);
    assert_eq!(json["sessions"].as_array().unwrap().len(), 1);

    let transcript_files: Vec<String> = fs::read_dir(bundle.join("transcripts"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(transcript_files, vec!["session-1.txt"]);
    let transcript_body = fs::read_to_string(bundle.join("transcripts/session-1.txt")).unwrap();
    assert!(
        transcript_body.contains("APP_SESSION_SENTINEL"),
        "{transcript_body}"
    );

    let raw_sqlite = fs::read(bundle.join("memorywhale.sqlite3")).unwrap();
    let raw_lossy = String::from_utf8_lossy(&raw_sqlite);
    for secret in [
        "APPLE_SECRET_SENTINEL",
        "CONFLICT_SECRET_SENTINEL",
        "UNTAGGED_SECRET_SENTINEL",
        "OTHER_SESSION_SECRET",
        "CONFLICT_SESSION_SECRET",
    ] {
        assert!(
            !raw_lossy.contains(secret),
            "leaked {secret} in exported memorywhale.sqlite3"
        );
    }

    let exported = Connection::open(bundle.join("memorywhale.sqlite3")).unwrap();
    let cmd_count: i64 = exported
        .query_row("SELECT COUNT(*) FROM command_runs", [], |r| r.get(0))
        .unwrap();
    let sess_count: i64 = exported
        .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(cmd_count, 1);
    assert_eq!(sess_count, 1);
}

#[test]
fn export_rejects_invalid_selector_and_extra_args_without_creating_bundle() {
    let store = TempStore::new("bad-args");
    let _conn = memorywhale_cli::storage::open_path(&store.db_path()).unwrap();

    for (bad, expected) in [
        (&["export", "bare-name"][..], "expected project:NAME"),
        (&["export", "project:app;bad"][..], "expected project:NAME"),
        (&["export", "project:app", "extra"][..], "usage: mw export"),
    ] {
        let out = store.mw(bad);
        assert!(!out.status.success(), "expected failure for {bad:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(expected),
            "expected '{expected}' for {bad:?}, got: {stderr}"
        );
    }
    assert!(
        !store.exports_dir().exists()
            || fs::read_dir(store.exports_dir()).unwrap().next().is_none(),
        "invalid export should not leave empty bundle dirs"
    );
}

#[test]
fn export_unfiltered_uses_consistent_snapshot_with_wal_writes() {
    let store = TempStore::new("unfiltered-wal");
    seed_store(&store);

    // Hold a live WAL writer connection open (no checkpoint) to mimic active capture.
    let writer = memorywhale_cli::storage::open_path(&store.db_path()).unwrap();
    writer
        .execute(
            "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stdout, stderr, notes, created_at)
             VALUES ('echo wal', '[\"echo\",\"wal\"]', '/work', 0, 'WAL_LIVE_SENTINEL', '', 'untagged', '2026-12-29T01:10:00Z')",
            [],
        )
        .unwrap();

    let out = store.mw(&["export"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let bundle = find_only_bundle(&store.exports_dir());
    let md = fs::read_to_string(bundle.join("memory.md")).unwrap();
    let json_text = fs::read_to_string(bundle.join("memory.json")).unwrap();
    assert!(md.contains("WAL_LIVE_SENTINEL"), "{md}");
    assert!(json_text.contains("WAL_LIVE_SENTINEL"), "{json_text}");

    let exported = Connection::open(bundle.join("memorywhale.sqlite3")).unwrap();
    let count: i64 = exported
        .query_row(
            "SELECT COUNT(*) FROM command_runs WHERE stdout = 'WAL_LIVE_SENTINEL'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        count, 1,
        "exported unfiltered sqlite should include live WAL writes"
    );
}
