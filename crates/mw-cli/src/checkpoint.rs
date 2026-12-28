//! Named database checkpoints. Keep SQLite in charge of locking and crash recovery.
use crate::{register_sql_functions, restrict_path_permissions, storage, LATEST_SCHEMA_VERSION};
use rusqlite::{
    backup::{Backup, StepResult},
    Connection, OpenFlags,
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

const USAGE: &str =
    "mw checkpoint create NAME | list [--json] | verify | compare NAME | inspect NAME [--json] | restore NAME --yes | delete NAME --yes";

fn path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    if name.is_empty()
        || name.len() > 64
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err("use 1–64 ASCII letters, digits, hyphens or underscores".into());
    }
    Ok(dir.join(format!("{name}.sqlite3")))
}

fn validate(db: &Connection) -> Result<(), String> {
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if version != LATEST_SCHEMA_VERSION {
        return Err(format!(
            "unsupported schema {version}, expected {LATEST_SCHEMA_VERSION}"
        ));
    }
    // Derive required columns from a fresh store, allowing extra desktop and legacy fields.
    let canonical = Connection::open_in_memory().map_err(|e| e.to_string())?;
    storage::initialize(&canonical)?;
    let columns =
        |conn: &Connection| -> rusqlite::Result<std::collections::BTreeSet<(String, String)>> {
            let mut stmt = conn.prepare(
                "SELECT t.name, c.name FROM sqlite_schema AS t JOIN pragma_table_info(t.name) AS c
             WHERE t.type='table' AND t.name NOT LIKE 'sqlite_%'",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect()
        };
    let expected = columns(&canonical).map_err(|e| e.to_string())?;
    let actual = columns(db).map_err(|e| e.to_string())?;
    if let Some((table, column)) = expected.difference(&actual).next() {
        return Err(format!("missing required column {table}.{column}"));
    }
    let result: String = db
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if result != "ok" {
        return Err("SQLite integrity check failed".into());
    }
    Ok(())
}

fn verified(file: &Path) -> Result<Connection, String> {
    if file.is_symlink() {
        return Err("refusing a checkpoint symlink".into());
    }
    let db = storage::open_read_only(file)?;
    db.execute_batch("BEGIN").map_err(|e| e.to_string())?;
    validate(&db).map_err(|e| {
        format!("invalid checkpoint or incompatible schema (expected {LATEST_SCHEMA_VERSION}): {e}")
    })?;
    Ok(db)
}

fn copy(source: &Connection, dest: &mut Connection) -> Result<(), String> {
    match Backup::new(source, dest)
        .and_then(|backup| backup.step(-1))
        .map_err(|e| e.to_string())?
    {
        StepResult::Done => Ok(()),
        _ => Err("database busy, checkpoint copy cancelled".into()),
    }
}

fn save(db: &Connection, file: &Path) -> Result<(), String> {
    // Publish only a complete verified copy. A hard link cannot overwrite a name.
    let tmp = file.with_extension(format!(
        "partial-{}",
        getrandom::u64().map_err(|e| e.to_string())?
    ));
    let mut options = fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let handle = options
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    let result = (|| {
        let mut dest = Connection::open(&tmp).map_err(|e| e.to_string())?;
        copy(db, &mut dest)?;
        dest.execute_batch("PRAGMA journal_mode=DELETE")
            .map_err(|e| e.to_string())?;
        drop(dest);
        drop(verified(&tmp)?);
        handle.sync_all().map_err(|e| e.to_string())?;
        fs::hard_link(&tmp, file).map_err(|e| format!("cannot publish checkpoint: {e}"))?;
        #[cfg(unix)]
        fs::File::open(file.parent().unwrap())
            .and_then(|dir| dir.sync_all())
            .map_err(|e| e.to_string())?;
        Ok(())
    })();
    drop(handle);
    let _ = fs::remove_file(tmp);
    result
}

fn restore(db: &Path, dir: &Path, file: &Path) -> Result<(), String> {
    if db.is_symlink() {
        return Err("refusing a live database symlink".into());
    }
    let source = verified(file)?;
    let mut live = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_WRITE)
        .map_err(|e| e.to_string())?;
    register_sql_functions(&live)?;
    live.busy_timeout(Duration::ZERO)
        .map_err(|e| e.to_string())?;
    // Exclusive locking mode retains the lock across COMMIT. No writer can
    // slip between the rollback copy and SQLite's own backup transaction.
    live.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE; COMMIT;")
        .map_err(|e| format!("close other connections before restoring: {e}"))?;
    validate(&live).map_err(|e| format!("invalid live database or incompatible schema: {e}"))?;
    restrict_path_permissions(db, false)?;
    let rollback = format!("rollback-{}", getrandom::u64().map_err(|e| e.to_string())?);
    save(&live, &path(dir, &rollback)?)?;
    copy(&source, &mut live)?;
    println!("Restored. Rollback checkpoint: {rollback}");
    Ok(())
}

// Compare in primary key order without copying transcripts or printing contents.
fn changes(live: &Connection, saved: &Connection, table: &str) -> rusqlite::Result<String> {
    let sql = format!("SELECT * FROM {table} ORDER BY id");
    let mut a = live.prepare(&sql)?;
    let mut b = saved.prepare(&sql)?;
    let mut columns = a.column_names().collect::<Vec<_>>();
    columns.sort_unstable();
    let mut other = b.column_names().collect::<Vec<_>>();
    other.sort_unstable();
    if columns != other {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let indexes = columns
        .iter()
        .map(|name| Ok((a.column_index(name)?, b.column_index(name)?)))
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut left = a.query([])?;
    let mut right = b.query([])?;
    let (mut x, mut y) = (left.next()?, right.next()?);
    let (mut add, mut remove, mut change) = (0u64, 0u64, 0u64);
    while x.is_some() || y.is_some() {
        let l = x.map(|r| r.get::<_, i64>("id")).transpose()?;
        let r = y.map(|r| r.get::<_, i64>("id")).transpose()?;
        if l == r {
            for &(i, j) in &indexes {
                if x.unwrap().get_ref(i)? != y.unwrap().get_ref(j)? {
                    change += 1;
                    break;
                }
            }
        } else if r.is_none() || (l.is_some() && l < r) {
            remove += 1;
        } else {
            add += 1;
        }
        if r.is_none() || (l.is_some() && l <= r) {
            x = left.next()?;
        }
        if l.is_none() || (r.is_some() && r <= l) {
            y = right.next()?;
        }
    }
    Ok(format!(
        "{table}: add {add}, remove {remove}, change {change}"
    ))
}

fn checkpoint_names(dir: &Path) -> Result<Vec<String>, String> {
    if !dir.try_exists().map_err(|e| e.to_string())? {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let file = entry.map_err(|e| e.to_string())?.path();
        if let Some(name) = file
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".sqlite3"))
        {
            if path(dir, name).is_ok()
                && file
                    .symlink_metadata()
                    .map_err(|e| e.to_string())?
                    .is_file()
            {
                names.push(name.to_owned());
            }
        }
    }
    names.sort();
    Ok(names)
}

pub fn run(db: &Path, args: &[String]) -> Result<(), String> {
    let dir = db.with_file_name("checkpoints");
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    if dir.is_symlink() {
        return Err("refusing a checkpoint directory symlink".into());
    }
    match args.as_slice() {
        ["create", name] => {
            let file = path(&dir, name)?;
            let source = storage::open_read_only(db)?;
            if !dir.exists() {
                fs::create_dir(&dir).map_err(|e| e.to_string())?;
            }
            restrict_path_permissions(&dir, true)?;
            save(&source, &file)?;
            println!("Created {name}");
        }
        ["list"] | ["list", "--json"] => {
            let json = args.len() == 2;
            let names = checkpoint_names(&dir)?;
            if json {
                println!("{}", serde_json::json!(names));
                return Ok(());
            }
            for name in names {
                println!("{name}");
            }
        }
        ["verify"] => {
            let names = checkpoint_names(&dir)?;
            if names.is_empty() {
                return Err("no checkpoints to verify".into());
            }
            let mut failed = 0;
            for name in &names {
                if verified(&path(&dir, name)?).is_ok() {
                    println!("{name}: ok");
                } else {
                    failed += 1;
                    println!("{name}: failed");
                }
            }
            if failed > 0 {
                return Err(format!("{failed} of {} checkpoints failed verification. Run mw checkpoint inspect NAME for details.", names.len()));
            }
        }
        ["compare", name] => {
            let saved = verified(&path(&dir, name)?)?;
            let live = verified(db)?;
            let lines = ["command_runs", "sessions", "bookmarks"]
                .map(|table| changes(&live, &saved, table));
            let lines = lines
                .into_iter()
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            println!(
                "Restore impact for {name} (selected tables only, by row ID):\n{}",
                lines.join("\n")
            );
        }
        ["inspect", name] | ["inspect", name, "--json"] => {
            let file = path(&dir, name)?;
            let _verified = verified(&file)?;
            let bytes = file.metadata().map_err(|e| e.to_string())?.len();
            if args.len() == 3 {
                println!(
                    "{}",
                    serde_json::json!({
                        "name": name, "schema": LATEST_SCHEMA_VERSION, "bytes": bytes, "integrity": "ok"
                    })
                );
            } else {
                println!("{name}: schema {LATEST_SCHEMA_VERSION}, {bytes} bytes, integrity ok");
            }
        }
        ["delete", name, "--yes"] => {
            let file = path(&dir, name)?;
            if !file
                .symlink_metadata()
                .map_err(|e| e.to_string())?
                .is_file()
            {
                return Err("expected a regular checkpoint file".into());
            }
            fs::remove_file(file).map_err(|e| e.to_string())?;
            println!("Deleted {name}");
        }
        ["delete", _] => {
            return Err("checkpoint deletion is permanent. Pass --yes to confirm".into())
        }
        ["restore", name, "--yes"] => {
            restrict_path_permissions(&dir, true)?;
            restore(db, &dir, &path(&dir, name)?)?;
        }
        ["restore", _] => {
            return Err("restore replaces the live database. Pass --yes to confirm".into())
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_backup_discards_partial_pages() {
        let source = Connection::open_in_memory().unwrap();
        source
            .execute_batch("CREATE TABLE incoming AS SELECT zeroblob(65536) AS data")
            .unwrap();
        let mut dest = Connection::open_in_memory().unwrap();
        dest.execute_batch("CREATE TABLE original AS SELECT 42 AS value")
            .unwrap();
        {
            let backup = Backup::new(&source, &mut dest).unwrap();
            assert!(matches!(backup.step(1).unwrap(), StepResult::More));
            // Drop the unfinished backup before the commit step.
        }
        assert_eq!(
            dest.query_row("SELECT value FROM original", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            42
        );
    }
}
