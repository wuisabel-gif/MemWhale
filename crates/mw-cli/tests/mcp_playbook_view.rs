//! `get_context` with `view: "playbook"` gives an agent the same block
//! `mw playbook` prints, for the repository the stdio server runs in or the
//! one the client names.

use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-mcp-playbook-{name}-{}", std::process::id()));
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

fn mw(store: &Path, cwd: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_mw"))
        .env("MEMORYWHALE_DATA_DIR", store)
        .env_remove("CLAUDECODE")
        .env_remove("CODEX_THREAD_ID")
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("run mw");
    assert!(out.status.success(), "mw {args:?} failed: {out:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// One `get_context` call on the real `mw-mcp` binary started in `cwd`:
/// whether it was an error, and its text.
fn get_context(store: &Path, cwd: &Path, arguments: Value) -> (bool, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw-mcp"))
        .env("MEMORYWHALE_DATA_DIR", store)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn mw-mcp");
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
        "name": "get_context",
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
    let result = &reply["result"];
    (
        result["isError"].as_bool().expect("isError"),
        result["content"][0]["text"]
            .as_str()
            .expect("text")
            .to_string(),
    )
}

#[test]
fn an_agent_is_given_the_block_mw_playbook_prints() {
    let (here, there, outside) = (repository("here"), repository("there"), dir("outside"));
    let store = dir("store");
    mw(
        &store,
        &here,
        &["remember", "run the tests with one thread"],
    );
    mw(&store, &there, &["remember", "generated code goes in gen/"]);
    let view = json!({"view": "playbook"});

    // Started in a repository, the server answers for that repository.
    let (error, text) = get_context(&store, &here, view.clone());
    assert!(!error, "{text}");
    assert_eq!(text, mw(&store, &here, &["playbook"]));
    assert!(text.contains("run the tests with one thread"), "{text}");
    assert!(!text.contains("generated code goes in gen/"), "{text}");

    // A directory the client names wins over where the server runs.
    let named = json!({"view": "playbook", "cwd": there.to_str().unwrap()});
    let (error, text) = get_context(&store, &here, named);
    assert!(!error, "{text}");
    assert_eq!(text, mw(&store, &there, &["playbook"]));

    // Lessons left out are counted after the block, never inside it.
    mw(&store, &here, &["remember", "this one expires", "ttl:7d"]);
    let (error, text) = get_context(&store, &here, view.clone());
    assert!(!error, "{text}");
    let block = mw(&store, &here, &["playbook"]);
    assert!(!block.contains("this one expires"), "{block}");
    assert_eq!(
        text,
        format!("{block}\n1 more lesson(s) were left out; `mw playbook --explain` in the repository says why.\n")
    );

    // Outside any repository there is no playbook, and the reply says so.
    let (error, text) = get_context(&store, &outside, view);
    assert!(error, "{text}");
    assert!(text.contains("not inside a git repository"), "{text}");

    // Without the view, get_context is what it was.
    let (error, text) = get_context(&store, &here, json!({}));
    assert!(!error, "{text}");
    assert!(text.starts_with("Most relevant memory"), "{text}");
}

#[test]
fn giving_an_agent_the_playbook_is_recorded_and_a_preview_is_not() {
    let (repo, store) = (repository("recorded"), dir("recorded-store"));
    mw(
        &store,
        &repo,
        &["remember", "run the tests with one thread"],
    );
    let explain = |store: &Path| mw(store, &repo, &["playbook", "--explain"]);
    assert!(!explain(&store).contains("given to an agent"));

    // Reading it at the terminal, or previewing the tool, records nothing.
    mw(&store, &repo, &["playbook"]);
    let preview = mw(
        &store,
        &repo,
        &["preview", "get_context", r#"{"view":"playbook"}"#],
    );
    assert!(
        preview.contains("run the tests with one thread"),
        "{preview}"
    );
    assert!(!explain(&store).contains("given to an agent"));

    // An agent asking over MCP does, once per lesson each time.
    let view = json!({"view": "playbook"});
    let (error, block) = get_context(&store, &repo, view.clone());
    assert!(!error, "{block}");
    let explained = explain(&store);
    assert!(
        explained.contains("; given to an agent once, on "),
        "{explained}"
    );
    get_context(&store, &repo, view);
    let explained = explain(&store);
    assert!(
        explained.contains("; given to an agent 2 times, last on "),
        "{explained}"
    );
    // The block an agent is given does not change for having been given.
    assert_eq!(mw(&store, &repo, &["playbook"]), block);
    let json: Value = serde_json::from_str(&mw(&store, &repo, &["playbook", "--json"])).unwrap();
    assert_eq!(json["lessons"][0]["delivered"], 2);
}
