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
    assert_eq!(run(&["list", "--json"], true).trim(), "[]");
    run(&["verify"], false);
    run(&["verify", "extra"], false);
    run(&["create", "../escape"], false);
    run(&["create", "start"], true);
    run(&["create", "start"], false);
    assert!(run(&["list"], true).contains("start"));
    run(&["create", "alpha"], true);
    assert_eq!(
        run(&["list", "--json"], true).trim(),
        r#"["alpha","start"]"#
    );
    assert_eq!(
        run(&["verify"], true).lines().collect::<Vec<_>>(),
        ["alpha: ok", "start: ok"]
    );
    assert!(run(&["inspect", "start"], true).contains("schema"));
    let info = run(&["inspect", "start", "--json"], true);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&info).unwrap(),
        serde_json::json!({
            "name": "start",
            "schema": memorywhale_cli::LATEST_SCHEMA_VERSION,
            "bytes": fs::metadata(dir.join("start.sqlite3")).unwrap().len(),
            "integrity": "ok"
        })
    );
    assert!(run(&["inspect", "start", "--bad"], false).is_empty());
    live.execute_batch(
        "INSERT INTO bookmarks(label,created_at) VALUES ('private-marker',CURRENT_TIMESTAMP)",
    )
    .unwrap();
    let preview = run(&["compare", "start"], true);
    assert!(preview.contains("bookmarks: add 0, remove 1, change 0"));
    assert!(!preview.contains("private-marker"));
    run(&["create", "edited"], true);
    live.execute_batch("UPDATE bookmarks SET label='changed'")
        .unwrap();
    assert!(run(&["compare", "edited"], true).contains("change 1"));
    live.execute_batch("DELETE FROM bookmarks").unwrap();
    assert!(run(&["compare", "edited"], true).contains("add 1"));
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
    assert_eq!(
        run(&["verify"], false).lines().collect::<Vec<_>>(),
        [
            "alpha: ok",
            "broken: failed",
            "edited: ok",
            "future: failed",
            "malformed: failed",
            "start: ok"
        ]
    );
    run(&["inspect", "malformed"], false);
    assert!(run(&["inspect", "malformed", "--json"], false).is_empty());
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
    let import = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_mw"))
            .env("HOME", &root)
            .env("MEMORYWHALE_DATA_DIR", &root)
            .args(args)
            .output()
            .unwrap()
    };
    let source = path.to_str().unwrap();
    let result = import(&["import", source, "--checkpoint"]);
    assert!(result.status.success(), "{result:?}");
    let listing = run(&["list"], true);
    let saved = listing
        .lines()
        .find(|s| s.starts_with("before-import-"))
        .unwrap();
    assert_eq!(
        value(&Connection::open(dir.join(format!("{saved}.sqlite3"))).unwrap()),
        "after"
    );
    let sample = root.join("sample.json");
    fs::write(&sample, "[]").unwrap();
    assert!(import(&[
        "knowledge",
        "import",
        "--checkpoint",
        "--dry-run",
        sample.to_str().unwrap()
    ])
    .status
    .success());
    assert_eq!(listing, run(&["list"], true));
    let valid = root.join("valid.sqlite3");
    fs::copy(&path, &valid).unwrap();
    fs::rename(&dir, root.join("held")).unwrap();
    fs::write(&dir, "blocked").unwrap();
    assert!(
        !import(&["import", valid.to_str().unwrap(), "--checkpoint"])
            .status
            .success()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn checkpoint_names_stop_at_64_ascii_bytes() {
    let root = std::env::temp_dir().join(format!(
        "mw-checkpoint-name-{}-{}",
        std::process::id(),
        getrandom::u64().unwrap()
    ));
    fs::create_dir(&root).unwrap();
    drop(memorywhale_cli::storage::open_path(&root.join("memorywhale.sqlite3")).unwrap());
    let create = |name: &str| {
        Command::new(env!("CARGO_BIN_EXE_mw"))
            .env("MEMORYWHALE_DATA_DIR", &root)
            .args(["checkpoint", "create", name])
            .output()
            .unwrap()
    };
    // Letters, digits, hyphens and underscores, exactly at the limit.
    let longest = "aZ09-_xy".repeat(8);
    assert_eq!(longest.len(), 64);
    let too_long = format!("{longest}z");
    // The last name is 33 characters but 66 bytes.
    let wide = "é".repeat(33);
    for name in [
        too_long.as_str(),
        "",
        " ",
        "two words",
        " start",
        "start ",
        "tab\tname",
        "line\nname",
        "café",
        "名前",
        wide.as_str(),
    ] {
        let out = create(name);
        assert!(!out.status.success(), "{name:?}: {out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("64 ASCII letters"),
            "{name:?}: {out:?}"
        );
    }
    let out = create(&longest);
    assert!(out.status.success(), "{out:?}");

    let published: Vec<_> = fs::read_dir(root.join("checkpoints"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(published, [format!("{longest}.sqlite3")]);
    fs::remove_dir_all(root).unwrap();
}
