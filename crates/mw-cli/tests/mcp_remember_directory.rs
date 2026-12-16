//! The MCP `remember` tool files a lesson under a directory, so the lesson
//! belongs to a repository: the one the stdio server was started in, or the
//! one the client names.

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-mcp-remember-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn repository(name: &str) -> PathBuf {
    let repo = dir(name);
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .status()
        .unwrap()
        .success());
    repo
}

/// One `remember` call on the real `mw-mcp` binary started in `cwd`.
fn remember(store: &Path, cwd: &Path, arguments: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw-mcp"))
        .env("MEMORYWHALE_DATA_DIR", store)
        // Saved as approved, so `mw memory publish` can show where it went.
        .env("MEMORYWHALE_REVIEW_AGENT_MEMORIES", "0")
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn mw-mcp");
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
        "name": "remember",
        "arguments": arguments,
        "_meta": {
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": {"name": "integration-test", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": {}
        }
    }});
    // Closing stdin ends the server's loop after it has replied.
    writeln!(child.stdin.take().unwrap(), "{request}").unwrap();
    let out = child.wait_with_output().expect("wait for mw-mcp");
    let reply = String::from_utf8_lossy(&out.stdout);
    let reply: Value = serde_json::from_str(reply.trim()).expect("one JSON-RPC reply");
    reply["result"].clone()
}

fn published(store: &Path, repo: &Path) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mw"))
        .env("MEMORYWHALE_DATA_DIR", store)
        .env_remove("CLAUDECODE")
        .env_remove("CODEX_THREAD_ID")
        .current_dir(repo)
        .args(["memory", "publish"])
        .output()
        .expect("run mw memory publish");
    assert!(out.status.success(), "{out:?}");
    std::fs::read_to_string(repo.join(".memorywhale/lessons.md")).unwrap_or_default()
}

#[test]
fn a_lesson_saved_over_stdio_belongs_to_a_repository() {
    let (here, there, store) = (repository("here"), repository("there"), dir("store"));

    let saved = remember(
        &store,
        &here,
        json!({"text": "run the tests with one thread"}),
    );
    assert_eq!(saved["isError"], false, "{saved}");
    let named = json!({"text": "generated code goes in gen/", "cwd": there.to_str().unwrap()});
    let saved = remember(&store, &here, named);
    assert_eq!(saved["isError"], false, "{saved}");

    // Each lesson is in the repository it was filed under and not the other.
    let here_lessons = published(&store, &here);
    assert!(
        here_lessons.contains("run the tests with one thread"),
        "{here_lessons}"
    );
    assert!(
        !here_lessons.contains("generated code goes in gen/"),
        "{here_lessons}"
    );
    let there_lessons = published(&store, &there);
    assert!(
        there_lessons.contains("generated code goes in gen/"),
        "{there_lessons}"
    );
    assert!(
        !there_lessons.contains("run the tests with one thread"),
        "{there_lessons}"
    );

    // A directory that is not a full path is refused and nothing is saved.
    let refused = remember(
        &store,
        &here,
        json!({"text": "nowhere", "cwd": "some/project"}),
    );
    assert_eq!(refused["isError"], true, "{refused}");
    assert!(!published(&store, &here).contains("nowhere"));
}
