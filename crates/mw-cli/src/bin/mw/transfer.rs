//! Build a fresh transfer database. Never put other projects on disk in it,
//! even transiently in a freelist, journal or deleted row.
use rusqlite::{functions::FunctionFlags, Connection};
use std::{fs, path::Path};

pub fn project(selector: &str) -> Result<&str, String> {
    selector
        .strip_prefix("project:")
        .filter(|s| {
            !s.is_empty()
                && s.chars().count() <= 128
                && s.chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
        .ok_or_else(|| {
            "expected project:NAME (letters, digits, dots, hyphens or underscores)".into()
        })
}

pub fn snapshot(file: &str, name: &str) -> Result<(), String> {
    let source = super::database_path()?;
    if !source.is_file() {
        return Err("no local store".into());
    }
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let handle = options
        .create_new(true)
        .write(true)
        .open(file)
        .map_err(|e| e.to_string())?;
    let result = Connection::open(file).and_then(|mut db| write_project(&mut db, &source, name));
    drop(handle);
    if let Err(err) = result {
        let _ = fs::remove_file(file);
        return Err(format!("cannot prepare project transfer: {err}"));
    }
    Ok(())
}

fn write_project(db: &mut Connection, source: &Path, name: &str) -> rusqlite::Result<()> {
    db.execute(
        "ATTACH DATABASE ?1 AS src",
        [source
            .to_str()
            .ok_or(rusqlite::Error::InvalidPath(source.into()))?],
    )?;
    db.create_scalar_function(
        "tagged",
        2,
        FunctionFlags::SQLITE_DETERMINISTIC | FunctionFlags::SQLITE_UTF8,
        |ctx| {
            let notes = ctx.get::<Option<String>>(0)?.unwrap_or_default();
            let name = ctx.get::<String>(1)?;
            let mut tags = notes
                .split_whitespace()
                .filter_map(|s| s.strip_prefix("project:"));
            Ok(tags.next() == Some(name.as_str()) && tags.all(|s| s == name))
        },
    )?;
    let tx = db.transaction()?;
    let version: i64 = tx.query_row("PRAGMA src.user_version", [], |r| r.get(0))?;
    if version != memorywhale_cli::LATEST_SCHEMA_VERSION {
        return Err(rusqlite::Error::InvalidQuery);
    }
    tx.pragma_update(None, "user_version", version)?;
    tx.execute("CREATE TABLE command_runs AS
            SELECT id,command,argv_json,cwd,exit_code,stdout,stderr,notes,created_at,agent,repository_id,repository_name,worktree_root
            FROM src.command_runs WHERE tagged(notes,?1)",[name])?;
    tx.execute("CREATE TABLE sessions AS
            SELECT id,coalesce(shell,'') AS shell,cwd,transcript_path,transcript,notes,started_at,ended_at,byte_count,status,repository_id,repository_name,worktree_root,project
            FROM src.sessions WHERE
        (project=?1 AND (instr(notes,'project:')=0 OR tagged(notes,?1))) OR (project IS NULL AND tagged(notes,?1))",[name])?;
    tx.execute("CREATE TABLE bookmarks AS
            SELECT id,label,cwd,created_at
            FROM src.bookmarks WHERE approved=1 AND status='active' AND expires_at IS NULL AND tagged(label,?1)",[name])?;
    let knowledge: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM src.sqlite_schema WHERE name='knowledge_memories')",
        [],
        |r| r.get(0),
    )?;
    if knowledge {
        tx.execute("CREATE TABLE knowledge_memories AS
            SELECT id,canonical_text,kind,scope,project,status,created_at,sensitivity
            FROM src.knowledge_memories WHERE scope='project' AND project=?1 AND sensitivity='internal' AND status IN ('approved','archived')",[name])?;
        tx.execute_batch(
            "CREATE TABLE knowledge_sources AS
            SELECT memory_id,platform,ingestion_method,captured_at,source_hash,conversation_ref
            FROM src.knowledge_sources WHERE memory_id IN (SELECT id FROM main.knowledge_memories)",
        )?;
    }
    tx.commit()
}

pub fn counts(file: &str) -> Result<String, String> {
    let db = memorywhale_cli::storage::open_read_only(Path::new(file))?;
    db.query_row(
        "SELECT (SELECT count(*) FROM command_runs),
              (SELECT count(*) FROM sessions), (SELECT count(*) FROM bookmarks)",
        [],
        |r| {
            let commands: i64 = r.get(0)?;
            let sessions: i64 = r.get(1)?;
            let notes: i64 = r.get(2)?;
            Ok(format!(
                "{commands} commands, {sessions} sessions, {notes} notes"
            ))
        },
    )
    .map_err(|e| e.to_string())
}

/// The project preview runs the transfer query in memory. The whole-store
/// preview holds a consistent read transaction without creating a snapshot.
pub fn preview(project: Option<&str>) -> Result<(), String> {
    let path = super::database_path()?;
    if !path.is_file() {
        return Err("no local store".into());
    }
    let mut db = if let Some(name) = project {
        let mut conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        write_project(&mut conn, &path, name).map_err(|e| e.to_string())?;
        conn
    } else {
        memorywhale_cli::storage::open_read_only(&path)?
    };
    let tx = db.transaction().map_err(|e| e.to_string())?;
    let report = inventory(&tx, project.is_some()).map_err(|e| e.to_string())?;
    if let Some(name) = project {
        println!(
            "Preview for project:{name}. Command output and session transcripts are included."
        );
    } else {
        println!("Preview for the entire database, including private data and tables the receiver does not import.");
    }
    println!("{report}No connection made. Nothing sent.");
    Ok(())
}

fn inventory(db: &Connection, scoped: bool) -> rusqlite::Result<String> {
    let mut report = String::new();
    let mut tables =
        db.prepare("SELECT name FROM main.sqlite_schema WHERE type='table' ORDER BY name")?;
    for name in tables.query_map([], |row| row.get::<_, String>(0))? {
        let name = name?;
        let table = name.replace('"', "\"\"");
        let count: i64 =
            db.query_row(&format!("SELECT count(*) FROM main.\"{table}\""), [], |r| {
                r.get(0)
            })?;
        let display = memorywhale_cli::strip_terminal_controls(&name);
        report.push_str(&format!("{display}: {count} rows\n"));
        if scoped
            && count > 0
            && matches!(
                name.as_str(),
                "command_runs" | "sessions" | "bookmarks" | "knowledge_memories"
            )
        {
            let mut stmt = db.prepare(&format!("SELECT id FROM main.\"{table}\" ORDER BY id"))?;
            report.push_str("  source IDs:");
            for id in stmt.query_map([], |r| r.get::<_, i64>(0))? {
                report.push_str(&format!(" {}", id?));
            }
            report.push('\n');
        }
    }
    Ok(report)
}

pub struct Temporary(pub std::path::PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
