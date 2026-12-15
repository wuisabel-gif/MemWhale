//! `mw playbook`: the lessons saved for one repository, printed as a short
//! block for an agent to read before it starts work.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-playbook-cli-{name}-{}", std::process::id()));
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

fn mw(store: &Path, cwd: &Path, args: &[&str]) -> String {
    let out = run(store, cwd, args);
    assert!(out.status.success(), "mw {args:?} failed: {out:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn lesson_lines(block: &str) -> usize {
    block.lines().filter(|l| l.starts_with("- #")).count()
}

#[test]
fn the_playbook_is_this_repositorys_lessons_and_nothing_else() {
    let (repo, elsewhere, store) = (dir("repo"), dir("elsewhere"), dir("store"));
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .status()
        .unwrap()
        .success());
    let inner = repo.join("crates");
    std::fs::create_dir_all(&inner).unwrap();

    // Before anything is saved, the block says so.
    let empty = mw(&store, &repo, &["playbook"]);
    assert!(
        empty.contains("- (no lessons saved for this repository yet)"),
        "{empty}"
    );

    mw(
        &store,
        &repo,
        &["remember", "run the tests with one thread"],
    );
    mw(&store, &inner, &["remember", "generated code goes in gen/"]);
    mw(
        &store,
        &elsewhere,
        &["remember", "a lesson from some other project"],
    );

    let block = mw(&store, &repo, &["playbook"]);
    assert!(
        block.starts_with("<!-- memorywhale:playbook:start"),
        "{block}"
    );
    assert!(
        block.ends_with("<!-- memorywhale:playbook:end -->\n"),
        "{block}"
    );
    assert!(
        block.contains("\"run the tests with one thread\""),
        "{block}"
    );
    assert!(block.contains("\"generated code goes in gen/\""), "{block}");
    assert!(block.contains("(written by a person, "), "{block}");
    assert!(!block.contains("some other project"), "{block}");
    assert_eq!(lesson_lines(&block), 2);

    // The same block from a subdirectory, and from outside by naming it.
    assert_eq!(mw(&store, &inner, &["playbook"]), block);
    let named = ["playbook", "--repo", repo.to_str().unwrap()];
    assert_eq!(mw(&store, &elsewhere, &named), block);

    // A limit ends the list; the count goes to stderr, not into the block.
    let one = run(&store, &repo, &["playbook", "--limit", "1"]);
    assert!(one.status.success(), "{one:?}");
    assert_eq!(lesson_lines(&String::from_utf8_lossy(&one.stdout)), 1);
    let note = String::from_utf8_lossy(&one.stderr);
    assert!(note.contains("1 lesson(s) left out"), "{note}");
    let none = mw(&store, &repo, &["playbook", "--max-chars", "10"]);
    assert_eq!(lesson_lines(&none), 0);

    // --explain and --json describe the same playbook.
    let explained = mw(&store, &repo, &["playbook", "--limit", "1", "--explain"]);
    assert!(
        explained.contains("1 lesson(s) shown, 1 left out."),
        "{explained}"
    );
    assert!(
        explained.contains("ranked below the last lesson that fit the size limit"),
        "{explained}"
    );
    let json: serde_json::Value =
        serde_json::from_str(&mw(&store, &repo, &["playbook", "--json"])).unwrap();
    assert_eq!(json["lessons"].as_array().unwrap().len(), 2);
    assert_eq!(json["left_out"].as_array().unwrap().len(), 0);
    assert_eq!(json["limits"]["lessons"], 12);
    assert_eq!(json["block"], block);

    // Reading it saved nothing.
    assert_eq!(mw(&store, &repo, &["playbook"]), block);
}

#[test]
fn a_mistake_on_the_command_line_says_what_to_type() {
    let (repo, outside, store) = (dir("args-repo"), dir("args-outside"), dir("args-store"));
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .status()
        .unwrap()
        .success());
    let fails_with = |cwd: &Path, args: &[&str], expected: &str| {
        let out = run(&store, cwd, args);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "mw {args:?} should fail");
        assert!(
            out.stdout.is_empty(),
            "mw {args:?} printed a block: {out:?}"
        );
        assert!(said.contains(expected), "mw {args:?} said: {said}");
    };
    fails_with(&outside, &["playbook"], "is not inside a git repository");
    fails_with(&repo, &["playbook", "--limit", "many"], "--limit needs");
    fails_with(&repo, &["playbook", "--max-chars"], "--max-chars needs");
    fails_with(&repo, &["playbook", "--repo"], "--repo needs a directory");
    fails_with(&repo, &["playbook", "--project", "x"], "unknown argument");
    fails_with(&repo, &["playbook", "--explain", "--json"], "use one");
    assert!(mw(&store, &repo, &["playbook", "--help"]).starts_with("usage: mw playbook"));
}
