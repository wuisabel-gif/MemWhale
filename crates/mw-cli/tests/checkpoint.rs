use rusqlite::Connection;
use std::{fs, process::Command};

#[test]
fn checkpoint_round_trip_and_failed_restores() {
    let root = std::env::temp_dir().join(format!(
        "mw-checkpoint-{}-{}",
        std::process::id(),
        getrandom::u64().unwrap()
    ));
    fs::create_dir(&root).unwrap();
    let db = root.join("memorywhale.sqlite3");
    let dir = root.join("checkpoints");
    let run = |args: &[&str], ok: bool| {
        let out = Command::new(env!("CARGO_BIN_EXE_mw"))
            .env("MEMORYWHALE_DATA_DIR", &root)
            .arg("checkpoint")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.success(), ok, "{args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let value = |c: &Connection| {
        c.query_row("SELECT value FROM marker", [], |r| r.get::<_, String>(0))
            .unwrap()
    };
    let live = memorywhale_cli::storage::open_path(&db).unwrap();
    live.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE marker(value); INSERT INTO marker VALUES ('before');").unwrap();
    run(&["create", "../escape"], false);
    run(&["create", "start"], true);
    run(&["create", "start"], false);
    assert!(run(&["list"], true).contains("start"));
    assert!(run(&["inspect", "start"], true).contains("schema"));
    live.execute("UPDATE marker SET value='after'", []).unwrap();
    run(&["restore", "start"], false);
    fs::write(dir.join("broken.sqlite3"), b"bad database").unwrap();
    run(&["restore", "broken", "--yes"], false);
    fs::copy(dir.join("start.sqlite3"), dir.join("future.sqlite3")).unwrap();
    Connection::open(dir.join("future.sqlite3"))
        .unwrap()
        .execute_batch("PRAGMA user_version=999")
        .unwrap();
    run(&["restore", "future", "--yes"], false);
    live.execute_batch("BEGIN IMMEDIATE").unwrap();
    run(&["restore", "start", "--yes"], false);
    live.execute_batch("ROLLBACK").unwrap();
    assert_eq!(value(&live), "after");
    drop(live);
    let malformed = dir.join("malformed.sqlite3");
    fs::copy(dir.join("start.sqlite3"), &malformed).unwrap();
    Connection::open(malformed)
        .unwrap()
        .execute_batch("ALTER TABLE bookmarks RENAME COLUMN label TO obsolete_label")
        .unwrap();
    run(&["inspect", "malformed"], false);
    run(&["restore", "malformed", "--yes"], false);
    assert_eq!(value(&Connection::open(&db).unwrap()), "after");
    assert!(!run(&["list"], true).contains("rollback-"));
    run(&["restore", "start", "--yes"], true);
    assert_eq!(value(&Connection::open(&db).unwrap()), "before");
    let names = run(&["list"], true);
    let rollback = names.lines().find(|n| n.starts_with("rollback-")).unwrap();
    let path = dir.join(format!("{rollback}.sqlite3"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }
    assert_eq!(value(&Connection::open(&path).unwrap()), "after");
    run(&["restore", rollback, "--yes"], true);
    assert_eq!(value(&Connection::open(&db).unwrap()), "after");
    run(&["delete", "start"], false);
    run(&["delete", "../escape", "--yes"], false);
    run(&["inspect", "start"], true);
    run(&["delete", "start", "--yes"], true);
    assert!(!dir.join("start.sqlite3").exists());
    assert!(path.is_file());
    assert_eq!(value(&Connection::open(&db).unwrap()), "after");
    fs::remove_dir_all(root).unwrap();
}
