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

#[test]
fn undoing_the_same_feedback_twice_fails_and_preserves_undone_record() {
    let store = dir("undo-twice-store");
    let work = dir("undo-twice-work");
    let lesson_id = remember_lesson(&store, &work, "Check migration rollback steps");
    let memory_id = 3_000_000_000_i64 + lesson_id;
    let memory_arg = memory_id.to_string();

    let add = run(&store, &work, &["feedback", "add", &memory_arg, "helpful"]);
    assert!(add.status.success(), "mw feedback add failed: {add:?}");
    let add_stdout = String::from_utf8_lossy(&add.stdout);
    let feedback_id: i64 = add_stdout
        .split_once("feedback #")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .and_then(|id| id.parse().ok())
        .unwrap_or_else(|| panic!("could not read feedback id from: {add_stdout}"));
    let feedback_arg = feedback_id.to_string();

    let first_undo = run(&store, &work, &["feedback", "undo", &feedback_arg]);
    assert!(first_undo.status.success(), "{first_undo:?}");
    assert!(first_undo.stderr.is_empty(), "{first_undo:?}");
    let first_stdout = String::from_utf8_lossy(&first_undo.stdout);
    assert!(
        first_stdout.contains(&format!("feedback #{feedback_id} undone")),
        "{first_stdout}"
    );

    let second_undo = run(&store, &work, &["feedback", "undo", &feedback_arg]);
    assert_eq!(second_undo.status.code(), Some(1), "{second_undo:?}");
    assert!(second_undo.stdout.is_empty(), "{second_undo:?}");
    let second_stderr = String::from_utf8_lossy(&second_undo.stderr);
    let expected =
        format!("no active feedback #{feedback_id} (it does not exist or was already undone)");
    assert!(second_stderr.contains(&expected), "{second_stderr}");

    let show = run(&store, &work, &["feedback", "show", &feedback_arg]);
    assert!(show.status.success(), "{show:?}");
    assert!(show.stderr.is_empty(), "{show:?}");
    let show_stdout = String::from_utf8_lossy(&show.stdout);
    assert!(
        show_stdout.contains(&format!("#{feedback_id} memory={memory_id} helpful ")),
        "{show_stdout}"
    );
    let undone = show_stdout
        .split_once("undone=")
        .map(|(_, rest)| rest.trim())
        .unwrap_or("");
    assert!(
        !undone.is_empty(),
        "expected undone timestamp: {show_stdout}"
    );
}

#[test]
fn list_with_a_memory_id_shows_only_that_memory() {
    let store = dir("list-filter-store");
    let work = dir("list-filter-work");
    let helpful =
        3_000_000_000_i64 + remember_lesson(&store, &work, "Always validate database connections");
    let outdated =
        3_000_000_000_i64 + remember_lesson(&store, &work, "Check migration rollback steps");
    assert_ne!(helpful, outdated);

    let entries = [(helpful, "helpful"), (outdated, "outdated")];
    for (memory_id, verdict) in entries {
        let add = run(
            &store,
            &work,
            &["feedback", "add", &memory_id.to_string(), verdict],
        );
        assert!(add.status.success(), "{add:?}");
    }

    let list = run(&store, &work, &["feedback", "list"]);
    assert!(list.status.success(), "{list:?}");
    let stdout = String::from_utf8_lossy(&list.stdout);
    assert_eq!(stdout.lines().count(), 2, "{stdout}");
    for (memory_id, verdict) in entries {
        let entry = format!("memory={memory_id} {verdict} ");
        assert!(stdout.contains(&entry), "{stdout}");
    }

    for (memory_id, verdict) in entries {
        let list = run(&store, &work, &["feedback", "list", &memory_id.to_string()]);
        assert!(list.status.success(), "{list:?}");
        let stdout = String::from_utf8_lossy(&list.stdout);
        assert_eq!(stdout.lines().count(), 1, "{stdout}");
        let entry = format!("memory={memory_id} {verdict} ");
        assert!(stdout.contains(&entry), "{stdout}");
    }
}
