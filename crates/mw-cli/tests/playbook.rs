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
    for flag in ["--limit", "--max-chars"] {
        let expected = format!("{flag} needs a whole number of at least 1");
        for value in ["0", "-1", "abc"] {
            let out = run(&store, &repo, &["playbook", flag, value]);
            assert_eq!(out.status.code(), Some(1), "{out:?}");
            assert!(out.stdout.is_empty());
            let said = String::from_utf8_lossy(&out.stderr);
            assert!(
                said.contains(&format!("{expected}\nusage: mw playbook")),
                "{said}"
            );
        }
    }
    assert!(run(&store, &repo, &["playbook", "--limit", "1"])
        .status
        .success());
    fails_with(&repo, &["playbook", "--repo"], "--repo needs a directory");
    fails_with(&repo, &["playbook", "--project", "x"], "unknown argument");
    fails_with(&repo, &["playbook", "--explain", "--json"], "use one");
    assert!(mw(&store, &repo, &["playbook", "--help"]).starts_with("usage: mw playbook"));
}

#[test]
fn into_keeps_one_block_current_in_a_file_the_person_also_writes() {
    let (repo, store) = (dir("into-repo"), dir("into-store"));
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .status()
        .unwrap()
        .success());
    let file = repo.join("AGENTS.md");
    let into = ["playbook", "--into", "AGENTS.md"];
    let read = || std::fs::read_to_string(&file).unwrap();

    // Nothing learned yet: no file is made, and one that exists is not touched.
    let said = mw(&store, &repo, &into);
    assert!(said.contains("was left alone"), "{said}");
    assert!(!file.exists());
    let mine = "# Rules for agents\n\nUse tabs.\n";
    std::fs::write(&file, mine).unwrap();
    mw(&store, &repo, &into);
    assert_eq!(read(), mine);

    mw(
        &store,
        &repo,
        &["remember", "run the tests with one thread"],
    );
    let said = mw(&store, &repo, &into);
    assert!(said.contains("wrote the playbook block"), "{said}");
    assert!(said.contains("Read it before you commit"), "{said}");
    assert!(!said.contains("memorywhale:playbook"), "{said}");
    let block = mw(&store, &repo, &["playbook"]);
    assert_eq!(read(), format!("{mine}\n{block}"));

    // Again with nothing new: the file is not rewritten.
    let said = mw(&store, &repo, &into);
    assert!(said.contains("already current"), "{said}");
    assert_eq!(read(), format!("{mine}\n{block}"));

    // My own text after the block, then a new lesson: only the block changes.
    std::fs::write(&file, format!("{mine}\n{block}\nMore rules.\n")).unwrap();
    mw(&store, &repo, &["remember", "generated code goes in gen/"]);
    mw(&store, &repo, &into);
    let block = mw(&store, &repo, &["playbook"]);
    assert_eq!(lesson_lines(&block), 2);
    assert_eq!(read(), format!("{mine}\n{block}\nMore rules.\n"));

    // A block cut in half, or a file that is not text, is refused and kept.
    let refused = |expected: &str| {
        let before = std::fs::read(&file).unwrap();
        let out = run(&store, &repo, &into);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{out:?}");
        assert!(said.contains(expected), "{said}");
        assert_eq!(std::fs::read(&file).unwrap(), before);
    };
    let cut = read().replace("<!-- memorywhale:playbook:end -->\n", "");
    std::fs::write(&file, cut).unwrap();
    refused("no end marker");
    std::fs::write(&file, [0xff, 0xfe, 0x00, 0xff]).unwrap();
    refused("was left alone");

    // --into does not mix with the two ways of reading.
    for other in ["--explain", "--json"] {
        let out = run(&store, &repo, &["playbook", "--into", "AGENTS.md", other]);
        assert!(!out.status.success(), "{out:?}");
    }
    let out = run(&store, &repo, &["playbook", "--into"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("--into needs a file"));
}

#[test]
fn into_says_what_is_wrong_with_a_directory_or_a_missing_folder() {
    let (repo, store) = (dir("into-bad-repo"), dir("into-bad-store"));
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .status()
        .unwrap()
        .success());

    // A directory is named as one, and nothing is written.
    let out = run(&store, &repo, &["playbook", "--into", "."]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.contains(". is a directory; name a file, such as ./AGENTS.md"),
        "{said}"
    );

    assert!(!repo.join("AGENTS.md").exists());

    // A missing folder is named, and is not created.
    let out = run(
        &store,
        &repo,
        &["playbook", "--into", "nodir/sub/AGENTS.md"],
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.contains("the folder nodir/sub does not exist; create it first"),
        "{said}"
    );
    assert!(!repo.join("nodir").exists());

    // A file that does not exist yet, in a folder that does, behaves as before.
    let said = mw(&store, &repo, &["playbook", "--into", "NEW.md"]);
    assert!(said.contains("was left alone"), "{said}");
    assert!(!repo.join("NEW.md").exists());
}
