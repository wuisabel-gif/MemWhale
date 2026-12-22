//! End-to-end checks of mw-serve HTTP endpoints and token handling.
#![cfg(unix)]

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::Duration;

fn modern_meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "http-it", "version": "1"},
        "io.modelcontextprotocol/clientCapabilities": {}
    })
}

fn sandbox(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "mw-mcp-http-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn wait_for_port(port: u16) {
    for _ in 0..50 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("mw-serve did not bind 127.0.0.1:{port}");
}

fn post_mcp(port: u16, body: &str) -> String {
    let request = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    send_http(port, &request)
}

fn send_http(port: u16, request: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn print_token_mints_and_reuses_the_file() {
    let dir = sandbox("print-token");
    let bin = env!("CARGO_BIN_EXE_mw-serve");
    let first = Command::new(bin)
        .arg("--print-token")
        .env("MEMORYWHALE_DATA_DIR", &dir)
        .env_remove("MEMORYWHALE_TOKEN")
        .output()
        .expect("print-token");
    assert!(first.status.success(), "{first:?}");
    let token = String::from_utf8(first.stdout).unwrap();
    let token = token.trim();
    assert_eq!(token.len(), 64, "expected 32-byte hex, got {token:?}");
    let file = std::fs::read_to_string(dir.join("serve.token")).unwrap();
    assert_eq!(file.trim(), token);

    let second = Command::new(bin)
        .arg("--print-token")
        .env("MEMORYWHALE_DATA_DIR", &dir)
        .env_remove("MEMORYWHALE_TOKEN")
        .output()
        .expect("print-token again");
    assert!(second.status.success());
    assert_eq!(String::from_utf8_lossy(&second.stdout).trim(), token);
}

#[test]
fn serve_mcp_discovers_current_protocol() {
    let dir = sandbox("serve");
    let port = free_port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw-serve"))
        .args(["--port", &port.to_string()])
        .env("MEMORYWHALE_DATA_DIR", &dir)
        .env_remove("MEMORYWHALE_TOKEN")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn mw-serve");
    wait_for_port(port);

    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "server/discover",
        "params": {"_meta": modern_meta()}
    })
    .to_string();
    let response = post_mcp(port, &body);
    let _ = child.kill();
    let _ = child.wait();

    assert!(
        response.starts_with("HTTP/1.1 200 OK"),
        "unexpected response: {response}"
    );
    assert!(response.contains("2026-07-28"));
    assert!(
        response.contains("\"resultType\":\"complete\""),
        "unexpected discovery result: {response}"
    );
}

#[test]
fn serve_mcp_accepts_rho_initialize_handshake() {
    let dir = sandbox("serve-rho");
    let port = free_port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw-serve"))
        .args(["--port", &port.to_string()])
        .env("MEMORYWHALE_DATA_DIR", &dir)
        .env_remove("MEMORYWHALE_TOKEN")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn mw-serve");
    wait_for_port(port);

    let init = post_mcp(
        port,
        &json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": {"roots": {"listChanged": false}},
                "clientInfo": {"name": "rho", "version": "2.2.0"}
            }
        })
        .to_string(),
    );
    assert!(init.starts_with("HTTP/1.1 200 OK"), "{init}");
    assert!(init.contains("2025-11-25"), "{init}");

    let listed = post_mcp(
        port,
        &json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        })
        .to_string(),
    );
    let _ = child.kill();
    let _ = child.wait();
    assert!(listed.starts_with("HTTP/1.1 200 OK"), "{listed}");
    assert!(listed.contains("recent_errors"), "{listed}");
}

#[test]
fn github_snapshot_api_is_opt_in_exact_and_read_only() {
    struct Server(std::process::Child);
    impl Drop for Server {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let dir = sandbox("github-api");
    let conn = memorywhale_cli::storage::open_path(&dir.join("memorywhale.sqlite3")).unwrap();
    let start = |api: bool| {
        let port = free_port();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_mw-serve"));
        if api {
            cmd.arg("--api");
        }
        let server = Server(
            cmd.args(["--port", &port.to_string()])
                .env("MEMORYWHALE_DATA_DIR", &dir)
                .env("MEMORYWHALE_TOKEN", "test-only")
                .env("PATH", &dir)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        );
        wait_for_port(port);
        (server, port)
    };
    let get = |port, selector: &str, auth: bool, status: u16| {
        let header = if auth {
            "Authorization: Bearer test-only\r\n"
        } else {
            ""
        };
        let response = send_http(port, &format!("GET /api/v1/github/pull?ref={selector} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{header}\r\n"));
        assert!(
            response.starts_with(&format!("HTTP/1.1 {status} ")),
            "{response}"
        );
        let body: Value = serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(body["api_version"], "v1");
        body
    };
    let dashboard = |port: u16, path: &str, auth: bool, status: u16| {
        let cookie = if auth {
            "Cookie: mw_token=test-only\r\n"
        } else {
            ""
        };
        let response = send_http(
            port,
            &format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{cookie}\r\n"),
        );
        assert!(
            response.starts_with(&format!("HTTP/1.1 {status} ")),
            "{}",
            response.lines().next().unwrap()
        );
        response.split_once("\r\n\r\n").unwrap().1.to_owned()
    };
    let selector = "octo%2Fexample%237";
    let path = format!("/github/pull?ref={selector}");
    let (off, port) = start(false);
    assert_eq!(
        get(port, selector, true, 404)["error"]["code"],
        "api_disabled"
    );
    assert!(!dashboard(port, "/", true, 200).contains("/github/pull"));
    dashboard(port, &path, true, 404);
    drop(off);
    let (server, port) = start(true);
    assert!(dashboard(port, "/", true, 200).contains("/github/pull"));
    assert!(dashboard(port, "/github/pull", true, 200).contains("name=\"ref\""));
    dashboard(port, &path, true, 404);
    dashboard(port, "/github/pull?ref=bad", true, 400);
    dashboard(port, &format!("{path}&ref"), true, 400);
    get(port, selector, false, 401);
    get(port, "octo/example%237@short", true, 400);
    assert_eq!(get(port, selector, true, 404)["error"]["code"], "not_found");
    conn.execute_batch(
        "CREATE TABLE github_pr_snapshots (
        repository TEXT COLLATE NOCASE, number INTEGER, head_sha TEXT, base_sha TEXT,
        url TEXT, title TEXT, state TEXT, imported_at TEXT, checks TEXT, statuses TEXT, reviews TEXT
    );",
    )
    .unwrap();
    let insert = |head: &str| {
        conn.execute(
            "INSERT INTO github_pr_snapshots VALUES ('octo/example',7,?1,?2,
            'https://github.com/octo/example/pull/7','token=private-value','open',
            '2026-01-01 00:00:00',?3,'','sam: APPROVED')",
            [head, &"b".repeat(40), &"測試".repeat(800)],
        )
        .unwrap();
    };
    let head = "a".repeat(40);
    insert(&head);
    get(port, "octo/example%237&ref=octo/example%238", true, 400);
    get(port, "octo/example%237&ref", true, 400);
    let snapshot = get(port, selector, true, 200);
    assert!(!snapshot.to_string().contains("private-value"));
    let data = &snapshot["data"];
    assert_eq!(data["head_sha"], head);
    assert_eq!(data["repository"], "octo/example");
    assert_eq!(data["number"], 7);
    assert!(data["checks"].as_str().unwrap().ends_with("[truncated]"));
    assert_eq!(data["reviews"], "sam: APPROVED");
    assert_eq!(data["statuses"], "");
    get(port, "other/example%237", true, 404);
    insert(&"c".repeat(40));
    get(port, selector, true, 409);
    assert_eq!(
        get(port, &format!("{selector}@{head}"), true, 200),
        snapshot
    );
    assert!(dashboard(port, &path, true, 409).contains("full head SHA"));
    conn.execute(
        "UPDATE github_pr_snapshots SET reviews = '<b>APPROVED</b>'",
        [],
    )
    .unwrap();
    let exact = format!("{path}@{head}");
    assert!(!dashboard(port, &exact, false, 401).contains("APPROVED"));
    let html = dashboard(port, &exact, true, 200);
    assert!(html.contains(&head) && html.contains("[truncated]"));
    assert!(html.contains("&lt;b&gt;APPROVED&lt;/b&gt;"));
    assert!(!html.contains("private-value"));
    drop(server);
    drop(conn);
    std::fs::remove_dir_all(dir).unwrap();
}
