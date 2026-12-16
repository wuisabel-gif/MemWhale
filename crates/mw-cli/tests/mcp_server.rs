//! End-to-end check of the `mw-mcp` server over real stdio.
//!
//! Spawns the actual binary against a hermetic temp data dir (via
//! `MEMORYWHALE_DATA_DIR`, the same env the server reads to resolve its DB),
//! speaks newline-delimited JSON-RPC 2.0 on its stdin/stdout, and asserts that
//! `tools/list` advertises all six tools and that each one returns a non-error
//! response — including on a fresh, empty database.
#![cfg(unix)]

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const TOOLS: [&str; 6] = [
    "recent_errors",
    "search_memory",
    "get_context",
    "remember",
    "similar_failures",
    "stats",
];

fn modern_meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {
            "name": "integration-test",
            "version": "1"
        },
        "io.modelcontextprotocol/clientCapabilities": {}
    })
}

/// Minimal valid arguments for each tool — enough to pass its required-field
/// check. Everything here must succeed against an empty store.
fn args_for(tool: &str, project_path: &std::path::Path) -> Value {
    let project_path = project_path.display().to_string();
    match tool {
        "search_memory" => json!({"query": "linker error", "project_path": project_path}),
        "get_context" => json!({"project_path": project_path}),
        "remember" => json!({"text": "integration-test lesson", "project_path": project_path}),
        "similar_failures" => json!({"error_text": "error: linking with cc failed"}),
        _ => json!({}),
    }
}

fn call_tool(dir: &std::path::Path, machine: &str, tool: &str, arguments: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw-mcp"))
        .env("MEMORYWHALE_DATA_DIR", dir)
        .env("MW_MACHINE", machine)
        .env("MEMORYWHALE_REVIEW_AGENT_MEMORIES", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mw-mcp");
    let request = json!({
        "jsonrpc":"2.0",
        "id":1,
        "method":"tools/call",
        "params":{
            "name":tool,
            "arguments":arguments,
            "_meta":modern_meta()
        }
    });
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{request}").unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "mw-mcp failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if let Ok(value) = serde_json::from_str::<Value>(line) {
            if value["id"] == json!(1) {
                return value;
            }
        }
    }
    panic!("no tool response")
}

fn file_uri(path: &std::path::Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let path = if path.starts_with('/') {
        path
    } else {
        format!("/{path}")
    };
    format!("file://{path}")
}

fn roots_calls(
    dir: &std::path::Path,
    machine: &str,
    workspace: &std::path::Path,
    calls: &[(&str, Value)],
) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw-mcp"))
        .env("MEMORYWHALE_DATA_DIR", dir)
        .env("MW_MACHINE", machine)
        .env("MEMORYWHALE_REVIEW_AGENT_MEMORIES", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn mw-mcp");
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let receive = || -> Value {
        loop {
            let line = rx
                .recv_timeout(Duration::from_secs(15))
                .expect("timed out waiting for an mw-mcp response");
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(value) = serde_json::from_str(&line) {
                return value;
            }
        }
    };

    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0","id":1,"method":"initialize","params":{
                "protocolVersion":"2025-11-25",
                "capabilities":{"roots":{"listChanged":true}},
                "clientInfo":{"name":"reconnect-test","version":"1"}
            }
        })
    )
    .unwrap();
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc":"2.0","method":"notifications/initialized"})
    )
    .unwrap();

    let roots_request = loop {
        let message = receive();
        if message.get("method").and_then(Value::as_str) == Some("roots/list") {
            break message;
        }
    };
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id": roots_request["id"].clone(),
            "result":{"roots":[{"uri":file_uri(workspace)}]}
        })
    )
    .unwrap();
    for (index, (tool, arguments)) in calls.iter().enumerate() {
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0",
                "id":2 + index as u64,
                "method":"tools/call",
                "params":{"name":tool,"arguments":arguments}
            })
        )
        .unwrap();
    }
    drop(stdin);

    let mut responses: Vec<Option<Value>> = vec![None; calls.len()];
    let mut remaining = calls.len();
    while remaining > 0 {
        let message = receive();
        if message.get("method").is_some() {
            continue;
        }
        let Some(id) = message.get("id").and_then(Value::as_u64) else {
            continue;
        };
        let Some(index) = id.checked_sub(2).and_then(|i| usize::try_from(i).ok()) else {
            continue;
        };
        if let Some(slot) = responses.get_mut(index) {
            if slot.is_none() {
                *slot = Some(message);
                remaining -= 1;
            }
        }
    }
    let status = child.wait().unwrap();
    assert!(status.success(), "mw-mcp exited with {status}");
    responses
        .into_iter()
        .map(|response| response.expect("missing tool response"))
        .collect()
}

fn response_text(response: &Value) -> String {
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("unexpected tool response: {response}"))
        .to_string()
}

#[test]
fn server_lists_and_calls_all_six_tools_on_empty_db() {
    let dir = std::env::temp_dir().join(format!("mw-mcp-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_mw-mcp"))
        .env("MEMORYWHALE_DATA_DIR", &dir)
        .env("MW_MACHINE", "integration-test-machine")
        .env("MEMORYWHALE_EXPECT_MACHINE", "integration-test-machine")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn mw-mcp");

    // Build the request batch: discovery, tools/list, then a call per tool.
    // ids: 1 = discover, 2 = tools/list, 3.. = one per tool (in TOOLS order).
    let mut requests = vec![
        json!({"jsonrpc": "2.0", "id": 1, "method": "server/discover",
               "params": {"_meta": modern_meta()}}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list",
               "params": {"_meta": modern_meta()}}),
    ];
    for (i, tool) in TOOLS.iter().enumerate() {
        requests.push(json!({
            "jsonrpc": "2.0", "id": 3 + i as i64, "method": "tools/call",
            "params": {"name": tool,             "arguments": args_for(tool, &dir), "_meta": modern_meta()}
        }));
    }

    // Write every request line-delimited, then close stdin so the server hits
    // EOF and exits its loop after replying.
    let mut stdin = child.stdin.take().unwrap();
    for req in &requests {
        writeln!(stdin, "{req}").unwrap();
    }
    drop(stdin);

    // Read all response lines on a worker thread so a hang fails the test via
    // the recv timeout instead of blocking CI forever.
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            if tx.send(line).is_err() {
                break;
            }
        }
    });

    // Collect one response per request id (8 total: discover + list + 6 calls).
    let mut by_id: std::collections::HashMap<i64, Value> = std::collections::HashMap::new();
    while by_id.len() < requests.len() {
        let line = rx
            .recv_timeout(Duration::from_secs(15))
            .expect("timed out waiting for an mw-mcp response");
        let v: Value = serde_json::from_str(&line).expect("valid JSON-RPC line");
        if let Some(id) = v.get("id").and_then(Value::as_i64) {
            by_id.insert(id, v);
        }
    }
    let _ = child.wait();

    let discover = &by_id[&1];
    assert_eq!(discover["result"]["resultType"], "complete");
    assert_eq!(discover["result"]["supportedVersions"][0], "2026-07-28");
    assert!(discover["result"]["capabilities"]["tools"].is_object());

    // tools/list must advertise all six tool names using the current result shape.
    let list = &by_id[&2];
    assert!(list.get("error").is_none(), "tools/list errored: {list}");
    assert_eq!(list["result"]["resultType"], "complete");
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|t| t.get("name").and_then(Value::as_str))
        .collect();
    for tool in TOOLS {
        assert!(
            names.contains(&tool),
            "tools/list missing {tool}: {names:?}"
        );
    }
    assert_eq!(names.len(), 6, "expected exactly 6 tools, got {names:?}");

    // Every tools/call — on the empty DB — echoes its id, has a result, no error.
    for (i, tool) in TOOLS.iter().enumerate() {
        let id = 3 + i as i64;
        let resp = &by_id[&id];
        assert_eq!(
            resp["id"].as_i64(),
            Some(id),
            "{tool}: id not echoed: {resp}"
        );
        assert!(
            resp.get("error").is_none(),
            "{tool} returned an error: {resp}"
        );
        assert!(resp.get("result").is_some(), "{tool} has no result: {resp}");
        assert_eq!(resp["result"]["resultType"], "complete", "{tool}: {resp}");
        assert_eq!(resp["result"]["isError"], false, "{tool}: {resp}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

// --- recall block of `stats`, end to end (issue #426) -----------------------

const ERR: &str = "error: linker `cc` not found";
const CWD: &str = "/mw-recall-it";

fn recall_sandbox(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-mcp-recall-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Record one command run with the real `mw-remember` binary.
fn remember(dir: &std::path::Path, exit: i64, stderr: &str, cmd: &[&str]) {
    let out = Command::new(env!("CARGO_BIN_EXE_mw-remember"))
        .env("MEMORYWHALE_DATA_DIR", dir)
        .args([
            "--cwd",
            CWD,
            "--exit-code",
            &exit.to_string(),
            "--stderr",
            stderr,
            "--",
        ])
        .args(cmd)
        .output()
        .expect("spawn mw-remember");
    assert!(out.status.success(), "mw-remember failed: {out:?}");
}

/// Send a failing Claude `PostToolUse` Bash payload through
/// `mw-remember --from-hook claude`; this is the path that shows (and
/// records) a recall note. Returns the hook's stdout.
fn claude_hook_failure(dir: &std::path::Path, command: &str) -> String {
    let payload = json!({
        "hook_event_name": "PostToolUse",
        "tool_name": "Bash",
        "cwd": CWD,
        "tool_input": {"command": command},
        "tool_response": {"stdout": "", "stderr": ERR, "is_error": true}
    });
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw-remember"))
        .args(["--from-hook", "claude"])
        .env("MEMORYWHALE_DATA_DIR", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mw-remember --from-hook");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().expect("wait mw-remember");
    assert!(out.status.success(), "{out:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Call the `stats` tool on the real `mw-mcp` binary and return its `recall` block.
fn mcp_stats_recall(dir: &std::path::Path) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw-mcp"))
        .env("MEMORYWHALE_DATA_DIR", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn mw-mcp");
    let req = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "stats", "arguments": {}, "_meta": modern_meta()}});
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{req}").unwrap();
    drop(stdin);

    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if !line.trim().is_empty() && tx.send(line).is_err() {
                break;
            }
        }
    });
    let resp: Value = loop {
        let line = rx
            .recv_timeout(Duration::from_secs(15))
            .expect("timed out waiting for stats");
        let v: Value = serde_json::from_str(&line).expect("valid JSON-RPC line");
        if v.get("id").and_then(Value::as_i64) == Some(1) {
            break v;
        }
    };
    let _ = child.wait();
    assert!(resp.get("error").is_none(), "stats errored: {resp}");
    assert_eq!(resp["result"]["isError"], false, "{resp}");
    let stats = resp["result"]
        .get("structuredContent")
        .cloned()
        .or_else(|| {
            resp["result"]["content"][0]["text"]
                .as_str()
                .and_then(|t| serde_json::from_str(t).ok())
        })
        .unwrap_or_else(|| panic!("no stats payload: {resp}"));
    stats["recall"].clone()
}

fn assert_recall(recall: &Value, shown: i64, followed: i64, worked: i64) {
    assert_eq!(recall["hints_shown"].as_i64(), Some(shown), "{recall}");
    assert_eq!(recall["followed"].as_i64(), Some(followed), "{recall}");
    assert_eq!(recall["worked"].as_i64(), Some(worked), "{recall}");
}

/// Fail, fix, pass: gives the store a recorded fix for `ERR`.
fn seed_known_fix(dir: &std::path::Path) {
    remember(dir, 101, ERR, &["cargo", "build"]);
    remember(dir, 0, "", &["xcode-select", "--install"]);
    remember(dir, 0, "", &["cargo", "build"]);
}

#[test]
fn stats_recall_is_all_zero_on_empty_db() {
    let dir = recall_sandbox("empty");
    assert_recall(&mcp_stats_recall(&dir), 0, 0, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stats_recall_counts_a_hint_that_was_followed_and_worked() {
    let dir = recall_sandbox("followed");
    seed_known_fix(&dir);
    let note = claude_hook_failure(&dir, "cargo build");
    assert!(
        note.contains("xcode-select --install"),
        "hook note: {note:?}"
    );
    remember(&dir, 0, "", &["xcode-select", "--install"]);
    remember(&dir, 0, "", &["cargo", "build"]);
    assert_recall(&mcp_stats_recall(&dir), 1, 1, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stats_recall_counts_a_hint_that_was_shown_but_not_followed() {
    let dir = recall_sandbox("ignored");
    seed_known_fix(&dir);
    let note = claude_hook_failure(&dir, "cargo build");
    assert!(
        note.contains("xcode-select --install"),
        "hook note: {note:?}"
    );
    assert_recall(&mcp_stats_recall(&dir), 1, 0, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mismatched_expected_machine_fails_before_creating_database() {
    let dir = std::env::temp_dir().join(format!("mw-mcp-machine-mismatch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mw-mcp"))
        .env("MEMORYWHALE_DATA_DIR", &dir)
        .env("MW_MACHINE", "machine-a")
        .args(["--expect-machine", "machine-b"])
        .output()
        .expect("spawn mismatched mw-mcp");

    assert!(
        !output.status.success(),
        "mismatched server unexpectedly ran"
    );
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("machine scope mismatch"),
        "stderr: {:?}",
        output.stderr
    );
    assert!(
        !dir.join("memorywhale.sqlite3").exists(),
        "mismatch created a database"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mismatched_expected_machine_environment_fails_before_database_creation() {
    let dir = std::env::temp_dir().join(format!(
        "mw-mcp-machine-env-mismatch-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mw-mcp"))
        .env("MEMORYWHALE_DATA_DIR", &dir)
        .env("MW_MACHINE", "machine-a")
        .env("MEMORYWHALE_EXPECT_MACHINE", "machine-b")
        .output()
        .expect("spawn environment-mismatched mw-mcp");

    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("machine scope mismatch"),
        "stderr: {:?}",
        output.stderr
    );
    assert!(!dir.join("memorywhale.sqlite3").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn expected_machine_flag_rejects_missing_value() {
    let output = Command::new(env!("CARGO_BIN_EXE_mw-mcp"))
        .args(["--expect-machine", "--list-tools"])
        .output()
        .expect("spawn mw-mcp with missing expected-machine value");
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--expect-machine requires"),
        "stderr: {:?}",
        output.stderr
    );
}

#[test]
fn list_tools_does_not_bypass_expected_machine_validation() {
    let binary = env!("CARGO_BIN_EXE_mw-mcp");
    let failures = [
        (
            Command::new(binary)
                .args(["--expect-machine", "--list-tools"])
                .output()
                .expect("spawn mw-mcp with missing expected machine"),
            "--expect-machine requires",
        ),
        (
            Command::new(binary)
                .args(["--expect-machine", "--invalid", "--list-tools"])
                .output()
                .expect("spawn mw-mcp with invalid expected machine"),
            "--expect-machine requires",
        ),
        (
            Command::new(binary)
                .env("MW_MACHINE", "machine-a")
                .args(["--expect-machine", "machine-b", "--list-tools"])
                .output()
                .expect("spawn mw-mcp with mismatched CLI machine"),
            "machine scope mismatch",
        ),
        (
            Command::new(binary)
                .env("MW_MACHINE", "machine-a")
                .env("MEMORYWHALE_EXPECT_MACHINE", "machine-b")
                .arg("--list-tools")
                .output()
                .expect("spawn mw-mcp with mismatched environment machine"),
            "machine scope mismatch",
        ),
    ];

    for (output, expected_error) in failures {
        assert_eq!(
            output.status.code(),
            Some(2),
            "unexpected status; stdout: {:?}, stderr: {:?}",
            output.stdout,
            output.stderr
        );
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected_error),
            "expected {expected_error:?}; stderr: {:?}",
            output.stderr
        );
    }

    let output = Command::new(binary)
        .env("MW_MACHINE", "machine-a")
        .arg("--expect-machine")
        .arg("machine-a")
        .arg("--list-tools")
        .output()
        .expect("spawn mw-mcp with matching machine and list-tools");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .collect::<Vec<_>>(),
        TOOLS
    );
}

#[test]
fn two_isolated_homes_do_not_cross_return_search_results() {
    let root = std::env::temp_dir().join(format!("mw-two-homes-{}", std::process::id()));
    let dir_a = root.join("a");
    let dir_b = root.join("b");
    let project = root.join("shared-project");
    std::fs::create_dir_all(&dir_a).unwrap();
    std::fs::create_dir_all(&dir_b).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    let project_path = project.to_string_lossy().into_owned();
    let canonical_project = std::fs::canonicalize(&project).unwrap();
    let canonical_project = canonical_project.to_string_lossy();

    call_tool(
        &dir_a,
        "machine-a",
        "remember",
        json!({"text":"secret memory only on machine A","project_path":project_path}),
    );
    call_tool(
        &dir_b,
        "machine-b",
        "remember",
        json!({"text":"secret memory only on machine B","project_path":project_path}),
    );

    let search_a = call_tool(
        &dir_a,
        "machine-a",
        "search_memory",
        json!({"query":"machine","project_path":project_path}),
    );
    let search_b = call_tool(
        &dir_b,
        "machine-b",
        "search_memory",
        json!({"query":"machine","project_path":project_path}),
    );
    let stats_a = call_tool(&dir_a, "machine-a", "stats", json!({}));
    let stats_b = call_tool(&dir_b, "machine-b", "stats", json!({}));

    let text_a = search_a["result"]["content"][0]["text"].as_str().unwrap();
    let text_b = search_b["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text_a.contains("machine A"), "{text_a}");
    assert!(!text_a.contains("machine B"), "{text_a}");
    assert!(text_b.contains("machine B"), "{text_b}");
    assert!(!text_b.contains("machine A"), "{text_b}");

    let stats_text_a = stats_a["result"]["content"][0]["text"].as_str().unwrap();
    let stats_text_b = stats_b["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        stats_text_a.contains("\"machine\":\"machine-a\""),
        "{stats_text_a}"
    );
    assert!(
        stats_text_b.contains("\"machine\":\"machine-b\""),
        "{stats_text_b}"
    );
    assert_ne!(stats_text_a, stats_text_b);

    let first_a = roots_calls(
        &dir_a,
        "machine-a",
        &project,
        &[
            ("search_memory", json!({"query":"machine"})),
            ("stats", json!({})),
        ],
    );
    let first_a_text = response_text(&first_a[0]);
    assert!(first_a_text.contains("machine A"), "{first_a_text}");
    assert!(!first_a_text.contains("machine B"), "{first_a_text}");
    let roots_stats_a = response_text(&first_a[1]);
    assert!(
        roots_stats_a.contains("\"machine\":\"machine-a\""),
        "{roots_stats_a}"
    );
    assert!(
        serde_json::from_str::<Value>(&roots_stats_a).unwrap()["workspace"]
            == canonical_project.as_ref(),
        "{roots_stats_a}"
    );
    assert!(
        roots_stats_a.contains("\"workspace_source\":\"roots\""),
        "{roots_stats_a}"
    );

    let reconnected_a = response_text(
        &roots_calls(
            &dir_a,
            "machine-a",
            &project,
            &[("search_memory", json!({"query":"machine"}))],
        )[0],
    );
    assert!(reconnected_a.contains("machine A"), "{reconnected_a}");
    assert!(!reconnected_a.contains("machine B"), "{reconnected_a}");

    let switched_b = roots_calls(
        &dir_b,
        "machine-b",
        &project,
        &[
            ("search_memory", json!({"query":"machine"})),
            ("stats", json!({})),
        ],
    );
    let switched_b_text = response_text(&switched_b[0]);
    assert!(switched_b_text.contains("machine B"), "{switched_b_text}");
    assert!(!switched_b_text.contains("machine A"), "{switched_b_text}");
    let roots_stats_b = response_text(&switched_b[1]);
    assert!(
        roots_stats_b.contains("\"machine\":\"machine-b\""),
        "{roots_stats_b}"
    );
    assert!(
        serde_json::from_str::<Value>(&roots_stats_b).unwrap()["workspace"]
            == canonical_project.as_ref(),
        "{roots_stats_b}"
    );
    assert_ne!(roots_stats_a, roots_stats_b);

    let back_to_a = response_text(
        &roots_calls(
            &dir_a,
            "machine-a",
            &project,
            &[("search_memory", json!({"query":"machine"}))],
        )[0],
    );
    assert!(back_to_a.contains("machine A"), "{back_to_a}");
    assert!(!back_to_a.contains("machine B"), "{back_to_a}");

    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn switching_roots_on_one_host_never_reuses_the_launch_workspace() {
    let store = recall_sandbox("switch");
    let a = store.join("app-old");
    let b = store.join("app");
    // Insert the out-of-scope failure last so it would win an unfiltered LIMIT 1.
    for (dir, marker) in [(&b, "bravo"), (&a, "alpha")] {
        assert!(Command::new("git")
            .args(["init", "-q"])
            .arg(dir)
            .status()
            .unwrap()
            .success());
        assert!(Command::new(env!("CARGO_BIN_EXE_mw"))
            .current_dir(dir)
            .env("MEMORYWHALE_DATA_DIR", &store)
            .args(["remember", marker])
            .output()
            .unwrap()
            .status
            .success());
        assert!(Command::new(env!("CARGO_BIN_EXE_mw-remember"))
            .current_dir(dir)
            .env("MEMORYWHALE_DATA_DIR", &store)
            .arg("--cwd")
            .arg(dir)
            .args([
                "--exit-code",
                "1",
                "--stderr",
                marker,
                "--",
                "cargo",
                "test"
            ])
            .output()
            .unwrap()
            .status
            .success());
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw-mcp"))
        .current_dir(&a)
        .env("MEMORYWHALE_DATA_DIR", &store)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let call = |id, name: &str, args: Value| {
        json!({
            "jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":args}
        })
    };
    let playbook = json!({"view":"playbook"});
    let messages = [
        json!({"jsonrpc":"2.0","id":10,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{"roots":{"listChanged":true}},"clientInfo":{"name":"switch","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":1,"result":{"roots":[{"uri":file_uri(&a)}]}}),
        call(11, "get_context", playbook.clone()),
        json!({"jsonrpc":"2.0","method":"notifications/roots/list_changed"}),
        call(12, "get_context", playbook.clone()),
        call(13, "recent_errors", json!({})),
        call(14, "remember", json!({"text":"stale","project_path":a})),
        json!({"jsonrpc":"2.0","id":2,"result":{"roots":[{"uri":file_uri(&b)}]}}),
        call(15, "get_context", playbook),
        call(16, "recent_errors", json!({"limit":1})),
        call(17, "get_context", json!({"view":"playbook","cwd":a})),
        call(
            18,
            "search_memory",
            json!({"query":"alpha","project_path":a}),
        ),
        call(19, "similar_failures", json!({"error_text":"alpha"})),
        call(
            20,
            "get_context",
            json!({"handoff":true,"project":"app-old"}),
        ),
    ];
    let mut input = child.stdin.take().unwrap();
    for message in messages {
        writeln!(input, "{message}").unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let replies: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let reply = |id: i32| replies.iter().find(|r| r["id"] == id).unwrap();
    assert!(response_text(reply(11)).contains("alpha"));
    for id in 12..=14 {
        assert!(reply(id)["error"]["message"]
            .as_str()
            .unwrap()
            .contains("pending"));
    }
    for id in [15, 16] {
        let text = response_text(reply(id));
        assert!(text.contains("bravo") && !text.contains("alpha"), "{text}");
    }
    for id in 17..=20 {
        assert!(
            reply(id)["error"]["message"]
                .as_str()
                .unwrap()
                .contains("workspace"),
            "{}",
            reply(id)
        );
    }
    std::fs::remove_dir_all(store).unwrap();
}
