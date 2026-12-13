use std::path::Path;
use std::process::Command;

fn context(dir: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mw"))
        .arg("context")
        .args(args)
        .env("MEMORYWHALE_DATA_DIR", dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn context_filters_lesson_visibility_before_project_and_limit() {
    let dir = std::env::temp_dir().join(format!(
        "mw-context-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap()
    ));
    std::fs::create_dir(&dir).unwrap();
    context(&dir, &[]);
    let db = rusqlite::Connection::open(dir.join("memorywhale.sqlite3")).unwrap();
    db.execute_batch(
        "INSERT INTO bookmarks(label, created_at, approved, status) VALUES
         ('project:demo visible', datetime('now'), 1, 'active'),
         ('project:other visible', datetime('now'), 1, 'active'),
         ('project:demo pending', datetime('now'), 0, 'active'),
         ('project:demo retired', datetime('now'), 1, 'stale'),
         ('project:demo replaced', datetime('now'), 1, 'superseded');",
    )
    .unwrap();
    drop(db);
    let all = context(&dir, &[]);
    let scoped = context(&dir, &["project:demo"]);
    let limited = context(&dir, &["project:demo", "--limit", "1"]);
    std::fs::remove_dir_all(dir).unwrap();

    assert!(all.contains("project:other visible"));
    for output in [&scoped, &limited] {
        assert!(!output.contains("project:other"), "{output}");
    }
    for output in [all, scoped, limited] {
        assert!(output.contains("project:demo visible"), "{output}");
        for hidden in ["pending", "retired", "replaced"] {
            assert!(!output.contains(hidden), "{output}");
        }
    }
}
