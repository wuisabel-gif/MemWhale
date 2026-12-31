use super::Term;
use memorywhale_cli::data_dir;
use rusqlite::{params, Connection, OpenFlags};
use std::{fs, path::Path};

const FILE: &str = "prompt-vocabulary.sqlite3";

fn error(e: impl std::fmt::Display) -> String {
    format!("prompt vocabulary: {e}")
}

fn valid(entry: &Term) -> bool {
    [&entry.original, &entry.term, &entry.meaning]
        .into_iter()
        .all(|text| {
            !text.is_empty()
                && text.trim() == text
                && text.chars().count() <= 256
                && !text.contains(|c: char| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
        })
}

fn open(dir: &Path, flags: OpenFlags) -> Result<Connection, String> {
    // Resolve aliases such as /var on macOS, but never follow a database symlink.
    #[cfg(unix)]
    let dir = dir.canonicalize().map_err(error)?;
    Connection::open_with_flags(dir.join(FILE), flags | OpenFlags::SQLITE_OPEN_NOFOLLOW)
        .map_err(error)
}

fn existing(flags: OpenFlags) -> Result<Option<Connection>, String> {
    let dir = data_dir()?;
    if !dir.join(FILE).try_exists().map_err(error)? {
        return Ok(None);
    }
    let db = open(&dir, flags)?;
    Ok(db
        .table_exists(None, "vocabulary")
        .map_err(error)?
        .then_some(db))
}

pub(super) fn load() -> Result<Vec<Term>, String> {
    let Some(db) = existing(OpenFlags::SQLITE_OPEN_READ_ONLY)? else {
        return Ok(Vec::new());
    };
    let mut stmt = db
        .prepare("SELECT original, term, meaning FROM vocabulary ORDER BY key")
        .map_err(error)?;
    let rows = stmt
        .query_map([], |row| {
            Ok(Term {
                original: row.get(0)?,
                term: row.get(1)?,
                meaning: row.get(2)?,
            })
        })
        .map_err(error)?;
    let mut terms = rows.collect::<rusqlite::Result<Vec<_>>>().map_err(error)?;
    terms.retain(valid);
    Ok(terms)
}

pub(super) fn teach(entry: &Term) -> Result<(), String> {
    store(entry, true).map(|_| ())
}

pub(super) fn learn(entry: &Term) -> Result<bool, String> {
    store(entry, false)
}

fn store(entry: &Term, replace: bool) -> Result<bool, String> {
    if !valid(entry) {
        return Err(error(
            "use 1 to 256 characters per field, without control characters or surrounding whitespace",
        ));
    }
    let dir = data_dir()?;
    fs::create_dir_all(&dir).map_err(error)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
        let file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(dir.join(FILE))
            .map_err(error)?;
        let meta = file.metadata().map_err(error)?;
        if !meta.is_file() || meta.nlink() != 1 {
            return Err(error("expected a private regular file"));
        }
        file.set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(error)?;
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE;
    #[cfg(not(unix))]
    let flags = flags | OpenFlags::SQLITE_OPEN_CREATE;
    let db = open(&dir, flags)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS vocabulary (
            key TEXT PRIMARY KEY, original TEXT NOT NULL, term TEXT NOT NULL, meaning TEXT NOT NULL
         )",
    )
    .map_err(error)?;
    db.execute(
        "INSERT INTO vocabulary (key, original, term, meaning) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(key) DO UPDATE SET
             original=excluded.original, term=excluded.term, meaning=excluded.meaning
             WHERE ?5",
        params![
            entry.original.to_lowercase(),
            entry.original,
            entry.term,
            entry.meaning,
            replace
        ],
    )
    .map(|count| count != 0)
    .map_err(error)
}

pub(super) fn forget(original: &str) -> Result<bool, String> {
    let Some(db) = existing(OpenFlags::SQLITE_OPEN_READ_WRITE)? else {
        return Ok(false);
    };
    db.execute(
        "DELETE FROM vocabulary WHERE key = ?1",
        [original.to_lowercase()],
    )
    .map(|n| n != 0)
    .map_err(error)
}
