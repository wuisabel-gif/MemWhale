use std::path::Path;
use std::process::Command;

fn run(dir: &Path, cmd: &str, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mw"))
        .arg(cmd)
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
    run(&dir, "context", &[]);
    let db = rusqlite::Connection::open(dir.join("memorywhale.sqlite3")).unwrap();
    db.execute_batch(
        "INSERT INTO bookmarks(label, created_at, approved, status) VALUES
         ('project:demo conflict visible', datetime('now'), 1, 'active'),
         ('project:other visible', datetime('now'), 1, 'active'),
         ('project:demo conflict pending', datetime('now'), 0, 'active'),
         ('project:demo conflict retired', datetime('now'), 1, 'stale'),
         ('project:demo conflict replaced', datetime('now'), 1, 'superseded');
         INSERT INTO command_runs(command, argv_json, stderr, exit_code, created_at)
         VALUES ('git','[\"git\",\"merge\"]','CONFLICT (content): Merge conflict in demo',1,datetime('now'));",
    )
    .unwrap();
    drop(db);
    let all = run(&dir, "context", &[]);
    let scoped = run(&dir, "context", &["project:demo"]);
    let limited = run(&dir, "context", &["project:demo", "--limit", "1"]);
    let git = run(&dir, "git-fix", &[]);
    let ask = run(&dir, "ask", &["conflict", "--preview"]);
    assert!(ask.contains("Help me debug a terminal failure"));
    std::fs::remove_dir_all(dir).unwrap();

    assert!(all.contains("project:other visible"));
    for output in [&scoped, &limited] {
        assert!(!output.contains("project:other"), "{output}");
    }
    for output in [all, scoped, limited, git, ask] {
        assert!(output.contains("project:demo conflict visible"), "{output}");
        for hidden in ["pending", "retired", "replaced"] {
            assert!(!output.contains(hidden), "{output}");
        }
    }
}
