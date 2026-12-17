//! `mw feedback add` takes a memory id, while `mw playbook` numbers lessons by
//! their bookmark id. Passing the lesson number names the memory id to use.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-feedback-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(store: &Path, cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mw"))
        .env("MEMORYWHALE_DATA_DIR", store)
        .env_remove("CLAUDECODE")
        .env_remove("CODEX_THREAD_ID")
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("run mw")
}

fn remember_lesson(store: &Path, cwd: &Path, text: &str) -> i64 {
    let out = run(store, cwd, &["remember", text]);
    assert!(out.status.success(), "mw remember failed: {out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    stdout
        .split_once("remembered #")
        .and_then(|(_, rest)| rest.split_once(':'))
        .and_then(|(id, _)| id.parse().ok())
        .unwrap_or_else(|| panic!("could not read lesson id from: {stdout}"))
}

#[test]
fn lesson_number_names_the_memory_id_to_use() {
    let store = dir("store");
    let work = dir("work");
    let lesson_id = remember_lesson(&store, &work, "Always validate database connections");
    let memory_id = 3_000_000_000_i64 + lesson_id;
    let lesson_arg = lesson_id.to_string();
    let memory_arg = memory_id.to_string();

    let out = run(&store, &work, &["feedback", "add", &lesson_arg, "helpful"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    let expected =
        format!("no memory with id {lesson_id}; lesson #{lesson_id} is memory {memory_id}");
    assert!(stderr.contains(&expected), "{stderr}");

    let list = run(&store, &work, &["feedback", "list"]);
    assert!(list.status.success(), "{list:?}");
    assert!(list.stdout.is_empty(), "{list:?}");

    for missing in ["999999999", &i64::MAX.to_string()] {
        let out = run(&store, &work, &["feedback", "add", missing, "helpful"]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(out.stdout.is_empty(), "{out:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        let expected = format!("no memory with id {missing} (list ids with `mw search`)");
        assert!(stderr.contains(&expected), "{stderr}");

        let list = run(&store, &work, &["feedback", "list"]);
        assert!(list.status.success(), "{list:?}");
        assert!(list.stdout.is_empty(), "{list:?}");
    }
    let out = run(&store, &work, &["feedback", "add", &memory_arg, "helpful"]);
    assert!(out.status.success(), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("recorded"), "{stdout}");

    let list = run(&store, &work, &["feedback", "list"]);
    assert!(list.status.success(), "{list:?}");
    let stdout = String::from_utf8_lossy(&list.stdout);
    assert!(stdout.contains(&format!("memory={memory_id}")), "{stdout}");
    assert!(stdout.contains("helpful"), "{stdout}");
}
