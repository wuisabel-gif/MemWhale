use rusqlite::Connection;
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

struct Store(std::path::PathBuf);
impl Store {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "mw-insights-{name}-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap()
        ));
        std::fs::create_dir(&root).unwrap();
        // macOS temp paths can traverse /var, a symlink rejected by integration checks.
        #[cfg(unix)]
        let root = root.canonicalize().unwrap();
        Self(root)
    }
    fn cmd(&self, bin: &str) -> Command {
        let mut cmd = Command::new(bin);
        cmd.env("MEMORYWHALE_DATA_DIR", self.0.join("data"))
            .env("HOME", &self.0)
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("RHO_HOME")
            .env_remove("CODEX_HOME");
        cmd
    }
    fn run(&self, args: &[&str]) -> String {
        let out = self
            .cmd(env!("CARGO_BIN_EXE_mw"))
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
    fn db(&self) -> Connection {
        Connection::open(self.0.join("data/memorywhale.sqlite3")).unwrap()
    }
}
impl Drop for Store {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn recap_groups_today_without_printing_raw_text() {
    let store = Store::new("recap");
    assert!(store.run(&["recap"]).contains("No activity"));
    store.db().execute_batch("INSERT INTO command_runs(command,argv_json,cwd,exit_code,created_at,agent) VALUES
        ('cargo','[\"cargo\",\"test\",\"PRIVATE\"]','/demo',1,datetime('now'),'codex'),
        ('git status','[]','/demo',0,datetime('now'),NULL),
        ('other','[]','/yesterday',1,datetime('now','localtime','-1 day','start of day','+12 hours','utc'),NULL);
        INSERT INTO sessions(cwd,started_at) VALUES('/demo',datetime('now'));
        INSERT INTO agent_turns(session_id,ts,direction,text,cwd) VALUES('1',datetime('now'),'user','PRIVATE','/demo');").unwrap();
    let text = store.run(&["recap"]);
    for key in [
        "/demo",
        "codex",
        "terminal/unknown",
        "tests ×1",
        "Commands 2 · Failed 1",
        "Sessions started 1",
        "Agent turns 1",
    ] {
        assert!(text.contains(key), "{text}");
    }
    let yesterday = store.run(&["recap", "--yesterday"]);
    assert!(yesterday.contains("/yesterday") && !yesterday.contains("/demo"));
    let week = store.run(&["recap", "--week"]);
    assert!(week.contains("/yesterday") && week.contains("/demo"));
    assert!(!store
        .cmd(env!("CARGO_BIN_EXE_mw"))
        .args(["recap", "--week", "--yesterday"])
        .output()
        .unwrap()
        .status
        .success());
    assert!(!text.contains("PRIVATE") && !text.contains("yesterday"));
}

#[test]
fn health_excludes_unapproved_and_respects_review() {
    let store = Store::new("health");
    store.run(&["health"]);
    let db = store.db();
    db.execute_batch(
        "INSERT INTO bookmarks(label,created_at,approved) VALUES
        ('use cargo build release','2020-01-01T00:00:00Z',1),
        ('use  cargo build release','2020-01-01T00:00:00Z',1),
        ('never use cargo build release','2020-01-01T00:00:00Z',1),
        ('private','2020-01-01T00:00:00Z',0);",
    )
    .unwrap();
    let output = store.run(&["health", "--json"]);
    let report: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(report["active_notes"], 3);
    assert_eq!(report["conflicts"].as_array().unwrap().len(), 2);
    assert_eq!(report["duplicate_groups"].as_array().unwrap().len(), 1);
    assert_eq!(report["potentially_stale_ids"].as_array().unwrap().len(), 3);
    assert!(!output.contains("cargo") && !output.contains("private"));
    let text = store.run(&["health"]);
    assert!(
        text.contains("3 older")
            && text.contains("Duplicate groups · 1")
            && text.contains("Conflict candidates · 2"),
        "{text}"
    );
    assert_eq!(
        db.query_row("SELECT COUNT(*) FROM contradiction_flags", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    store.run(&["contradictions", "3000000001", "3000000003"]);
    store.run(&["contradictions", "reject", "1"]);
    assert!(store.run(&["health"]).contains("Conflict candidates · 1"));
}

#[test]
fn onboard_only_suggests() {
    let store = Store::new("onboard");
    let dir = store.0.join(".cursor");
    std::fs::create_dir(&dir).unwrap();
    assert!(store.run(&["onboard"]).contains("mw integrate cursor"));
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0);
    assert!(!store.0.join("data").exists());
}

fn onboard_json(store: &Store) -> Value {
    let path = store.0.join("empty-bin");
    std::fs::create_dir_all(&path).unwrap();
    let out = store
        .cmd(env!("CARGO_BIN_EXE_mw"))
        .env("PATH", &path)
        .env_remove("HERMES_HOME")
        .args(["onboard", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

#[test]
fn onboard_json_reports_states_without_secrets_or_changes() {
    let store = Store::new("onboard-json");
    let empty = onboard_json(&store);
    assert_eq!(empty["clients"], json!([]), "{empty}");
    assert_eq!(empty["settings_changed"], false);

    std::fs::create_dir(store.0.join(".cursor")).unwrap();
    std::fs::create_dir(store.0.join(".hermes")).unwrap();
    std::fs::create_dir(store.0.join(".gemini")).unwrap();
    let secret = "SYNTHETIC_SECRET_TOKEN_12345";
    let gemini_settings = format!(
        r#"{{"mcpServers":{{"memorywhale":{{"command":"/old/mw-mcp","env":{{"TOKEN":"{secret}"}}}}}}}}"#
    );
    let settings_path = store.0.join(".gemini/settings.json");
    std::fs::write(&settings_path, &gemini_settings).unwrap();

    let report = onboard_json(&store);
    let text = report.to_string();
    let home = store.0.to_string_lossy().into_owned();
    assert!(!text.contains(secret) && !text.contains(&home), "{text}");
    let clients = report["clients"].as_array().unwrap();
    let find = |id: &str| clients.iter().find(|c| c["client"] == id).unwrap().clone();
    let cursor = find("cursor");
    assert_eq!(cursor["mcp"], "unconfigured", "{text}");
    assert_eq!(cursor["suggested_command"], "mw integrate cursor");
    let gemini = find("gemini");
    assert_eq!(gemini["mcp"], "stale", "{text}");
    assert_eq!(gemini["suggested_command"], "mw integrate gemini");
    let hermes = find("hermes");
    assert_eq!(hermes["mcp"], "unknown", "{text}");
    assert_eq!(hermes["suggested_command"], "mw integrate hermes");
    assert_eq!(clients.len(), 3, "{text}");

    assert_eq!(
        std::fs::read_to_string(&settings_path).unwrap(),
        gemini_settings
    );
    assert_eq!(
        std::fs::read_dir(store.0.join(".cursor")).unwrap().count(),
        0
    );
    assert!(!store.0.join("data").exists());
}

#[test]
fn preview_matches_stdio_and_cannot_write() {
    let store = Store::new("preview");
    for args in [
        vec!["preview", "remember", r#"{"text":"private"}"#],
        vec!["preview", "get_context", "[]"],
        vec!["preview", "stats", "oops"],
    ] {
        assert!(!store
            .cmd(env!("CARGO_BIN_EXE_mw"))
            .args(args)
            .output()
            .unwrap()
            .status
            .success());
    }
    assert!(!store.0.join("data").exists());
    store.run(&["preview"]);
    store.db().execute_batch("INSERT INTO command_runs(command,argv_json,stderr,exit_code,created_at) VALUES('cargo','[\"cargo\"]','example failure',1,datetime('now'));").unwrap();
    let text = store.run(&["preview", "recent_errors", r#"{"limit":1}"#]);
    let mut child = store
        .cmd(env!("CARGO_BIN_EXE_mw-mcp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for msg in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","clientInfo":{"name":"test","version":"1"},"capabilities":{}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"recent_errors","arguments":{"limit":1}}}),
    ] {
        writeln!(input, "{msg}").unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    let response: Value = serde_json::from_str(
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .last()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(response["result"]["content"][0]["text"], text, "{response}");
    assert!(text.contains("example failure"));
}

#[test]
fn recap_recognizes_windows_executable_names() {
    let store = Store::new("recap-windows");
    assert!(store.run(&["recap"]).contains("No activity"));
    store
        .db()
        .execute_batch(
            "INSERT INTO command_runs(command,argv_json,cwd,exit_code,created_at,agent) VALUES
        ('git.exe commit','[]','/win',0,datetime('now'),NULL),
        ('cargo.exe test','[]','/win',0,datetime('now'),NULL),
        ('npm.cmd test','[]','/win',0,datetime('now'),NULL),
        ('C:\\tools\\Git.EXE status','[]','/win',0,datetime('now'),NULL),
        ('cargo.exe','[\"cargo.exe\",\"test\",\"PRIVATE\"]','/win',0,datetime('now'),NULL);",
        )
        .unwrap();
    let exe = r"C:\Program Files\Git\cmd\Git.EXE";
    let line = r#""C:\Program Files\nodejs\npm.cmd" test PRIVATE"#;
    for (command, argv) in [
        (exe, json!([exe, "commit", "-m", "PRIVATE"])),
        (line, json!([line])),
        ("cargo test", json!(["cargo test"])),
    ] {
        store
            .db()
            .execute(
                "INSERT INTO command_runs(command,argv_json,cwd,exit_code,created_at)
             VALUES (?1,?2,'/win',0,datetime('now'))",
                [command, &argv.to_string()],
            )
            .unwrap();
    }
    let text = store.run(&["recap"]);
    assert!(text.contains("commit attempts ×2"), "{text}");
    assert!(text.contains("tests ×5"), "{text}");
    assert!(text.contains("version control ×1"), "{text}");
    assert!(!text.contains("other ×"), "{text}");
    assert!(!text.contains("PRIVATE"), "{text}");
}

fn recap_json(store: &Store, args: &[&str]) -> Value {
    let out = store
        .cmd(env!("CARGO_BIN_EXE_mw"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "recap JSON command failed {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("invalid recap JSON {e}: {text}"))
}

#[test]
fn recap_json_reports_counts_per_folder_without_private_text() {
    let store = Store::new("recap-json");
    let today = chrono::Local::now().date_naive().to_string();
    let empty = recap_json(&store, &["recap", "--json"]);
    assert_eq!(empty["start"], today);
    assert_eq!(empty["end"], today);
    assert_eq!(empty["folders"], json!([]), "{empty}");

    store.db().execute_batch("INSERT INTO command_runs(command,argv_json,cwd,exit_code,created_at,agent) VALUES
        ('cargo','[\"cargo\",\"test\",\"PRIVATE\"]','/demo',1,datetime('now'),'codex'),
        ('git status','[]','/demo',0,datetime('now'),NULL),
        ('other','[]','/yesterday',1,datetime('now','localtime','-1 day','start of day','+12 hours','utc'),NULL);
        INSERT INTO sessions(cwd,started_at) VALUES('/demo',datetime('now'));
        INSERT INTO agent_turns(session_id,ts,direction,text,cwd) VALUES('1',datetime('now'),'user','PRIVATE','/demo');").unwrap();

    let report = recap_json(&store, &["recap", "--json"]);
    let text = report.to_string();
    assert!(
        !text.contains("PRIVATE") && !text.contains("yesterday"),
        "{text}"
    );
    assert_eq!(report["folders"].as_array().unwrap().len(), 1, "{text}");
    assert_eq!(
        report["folders"][0],
        json!({
            "folder": "/demo",
            "sessions": 1,
            "turns": 1,
            "commands": 2,
            "failures": 1,
            "sources": {"codex": 1, "terminal/unknown": 1},
            "tasks": {"tests": 1, "version control": 1}
        }),
        "{text}"
    );

    let week = recap_json(&store, &["recap", "--week", "--json"]);
    assert_eq!(week["folders"].as_array().unwrap().len(), 2, "{week}");
    assert_eq!(week["folders"][1]["folder"], "/yesterday", "{week}");

    let yesterday = recap_json(&store, &["recap", "--yesterday", "--json"]);
    assert_eq!(
        yesterday["folders"][0]["folder"], "/yesterday",
        "{yesterday}"
    );
    assert_eq!(
        yesterday["folders"].as_array().unwrap().len(),
        1,
        "{yesterday}"
    );

    for args in [
        vec!["recap", "--json", "--week", "--yesterday"],
        vec!["recap", "--json", "--json"],
        vec!["recap", "--json", "--today"],
    ] {
        assert!(!store
            .cmd(env!("CARGO_BIN_EXE_mw"))
            .args(&args)
            .output()
            .unwrap()
            .status
            .success());
    }
}

fn prompt_rpc(store: &Store, requests: Vec<Value>) -> Vec<Value> {
    let mut child = store
        .cmd(env!("CARGO_BIN_EXE_mw-mcp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for (id, mut req) in requests.into_iter().enumerate() {
        req["jsonrpc"] = json!("2.0");
        req["id"] = json!(id);
        writeln!(input, "{req}").unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn init() -> Value {
    json!({"method":"initialize","params":{"protocolVersion":"2025-11-25","clientInfo":{"name":"rho"}}})
}
fn prompt(name: &str, args: Value) -> Value {
    json!({"method":"prompts/get","params":{"name":name,"arguments":args}})
}

#[test]
fn rho_composer_prompts_are_discoverable_and_expansion_never_saves() {
    let store = Store::new("composer");
    let replies = prompt_rpc(
        &store,
        vec![
            init(),
            json!({"method":"prompts/list"}),
            prompt("search", json!({"query":"cargo build"})),
            prompt("recall", json!({"project":"demo"})),
            prompt("save", json!({"text":"project:demo todo: check lockfile"})),
            prompt("handoff", json!({"project":"demo"})),
            prompt("unknown", json!({})),
            prompt("failure", json!({"project":"demo"})),
            prompt("search", json!({"query":false})),
            prompt("save", json!({"text":"  "})),
            prompt("handoff", json!({"project":"demo","extra":"x"})),
        ],
    );
    assert!(replies[0]["result"]["capabilities"]["prompts"].is_object());
    let names: Vec<_> = replies[1]["result"]["prompts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["search", "recall", "save", "handoff", "failure"]);
    for (reply, expected) in replies[2..6].iter().zip([
        "search_memory",
        "get_context",
        "explicit confirmation",
        "No recorded handoff",
    ]) {
        assert!(reply["result"]["messages"][0]["content"]["text"]
            .as_str()
            .unwrap()
            .contains(expected));
    }
    for reply in &replies[6..] {
        assert_eq!(reply["error"]["code"], -32602);
    }
    assert!(!store.0.join("data/memorywhale.sqlite3").exists());
}

#[test]
fn handoff_and_fixes_are_bounded_and_project_local() {
    let store = Store::new("handoff");
    store.run(&["recap"]);
    let db = store.db();
    for label in [
        "project:demo decision: oldest",
        "project:demo decision: second",
        "project:demo decision: third",
        "project:demo decision: newest",
        "project:demo todo: rerun tests",
        "project:demo2 todo: PRIVATE",
        "project:demo linker error fix: set SDK",
        "project:demo linker error fix: set SDK",
        "project:demo2 linker error fix: PRIVATE",
    ] {
        db.execute(
            "INSERT INTO bookmarks(label,created_at) VALUES(?1,'2026-02-01')",
            [label],
        )
        .unwrap();
    }
    db.execute(
        "INSERT INTO bookmarks(label,created_at,expires_at)
         VALUES('project:demo linker error fix: PRIVATE','2025-01-01','2025-01-02T00:00:00Z')",
        [],
    )
    .unwrap();
    db.execute("INSERT INTO bookmarks(label,created_at,approved) VALUES('project:demo todo: PRIVATE','2026-01-01',0)",[]).unwrap();
    db.execute(
        "INSERT INTO bookmarks(label,created_at) VALUES(?1,'2026-02-01')",
        [format!("project:demo {}TAIL", "鲸".repeat(250))],
    )
    .unwrap();
    let preview = store.run(&[
        "preview",
        "get_context",
        r#"{"project":"demo","handoff":true}"#,
    ]);
    assert!(preview.contains("…") && !preview.contains("TAIL"));
    assert!(preview.contains("note #4") && preview.contains("2026-02-01"));
    assert!(preview.find("newest").unwrap() < preview.find("second").unwrap());
    assert!(!preview.contains("oldest") && !preview.contains("PRIVATE"));
    assert!(preview.contains("rerun tests"));
    let replies = prompt_rpc(
        &store,
        vec![
            init(),
            prompt("handoff", json!({"project":"demo"})),
            prompt("failure", json!({"project":"demo","error":"linker error"})),
        ],
    );
    assert!(replies[1].to_string().contains("newest"));
    assert!(!replies[2].to_string().contains("PRIVATE"));
    assert_eq!(replies[2].to_string().matches("set SDK").count(), 1);
}

#[test]
fn rho_resume_uses_only_latest_real_failure_and_deduplicates_retries() {
    let store = Store::new("resume");
    store.run(&["recap"]);
    let root = store.0.to_str().unwrap();
    let mut event: Value =
        serde_json::from_str::<Vec<Value>>(include_str!("fixtures/rho-2.10/hooks.json")).unwrap()
            [1]["event"]
            .clone();
    event["workspace"]["root"] = json!(root);
    event["payload"]["capability"]["working_directory"] = json!(root);
    event["payload"]["capability"]["shell_command"] = json!("cargo test");
    let record = |exit: i32, error: &str| {
        let mut payload = event.clone();
        payload["payload"]["process"] = json!({"exit_code":exit,"stdout":"","stderr":error});
        if exit == 0 {
            payload["payload"]["status"] = json!("succeeded");
            payload["payload"]["failure"] = Value::Null;
        }
        let mut child = store
            .cmd(env!("CARGO_BIN_EXE_mw-remember"))
            .args(["--from-hook", "rho"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(), "{payload}").unwrap();
        assert!(child.wait().unwrap().success());
    };
    let preview = || {
        store.run(&[
            "preview",
            "get_context",
            &json!({"project":root,"handoff":true}).to_string(),
        ])
    };
    record(1, "error: missing SDK");
    record(0, "");
    assert!(!preview().contains("passed later"));
    record(1, "error: missing SDK");
    record(1, "error: missing SDK");
    assert_eq!(preview().matches("passed later").count(), 1);
    record(1, "");
    assert!(!preview().contains("passed later"));
}

#[test]
fn recap_markdown_matches_json_and_keeps_private_data_out() {
    let store = Store::new("recap-markdown");
    let empty = store.run(&["recap", "--markdown"]);
    assert!(empty.contains("No activity recorded for this period."));
    store.db().execute_batch(r#"INSERT INTO command_runs(command,argv_json,cwd,exit_code,stderr,created_at,agent) VALUES
        ('cargo','["cargo","test","SECRET_ARG"]','/demo',1,'SECRET_OUTPUT',datetime('now'),'codex'),
        ('cargo','["cargo","test"]','/demo',0,'',datetime('now'),'codex'),
        ('git status','[]','/past',0,'',datetime('now','localtime','-1 day','start of day','+12 hours','utc'),NULL);
        INSERT INTO sessions(cwd,started_at) VALUES('/demo',datetime('now'));
        INSERT INTO agent_turns(session_id,ts,direction,text,cwd) VALUES('1',datetime('now'),'user','SECRET_CHAT','/demo');"#).unwrap();
    let report = recap_json(&store, &["recap", "--json"]);
    let a = &report["folders"][0];
    let md = store.run(&["recap", "--markdown"]);
    assert!(md.starts_with(&format!(
        "# Daily recap · {} · local time",
        report["start"].as_str().unwrap()
    )));
    assert!(md.contains("## /demo") && !md.contains("/past") && !md.contains("SECRET"));
    assert!(md.contains(&format!(
        "- Sessions started {} · Agent turns {} · Commands {} · Failed {}",
        a["sessions"], a["turns"], a["commands"], a["failures"]
    )));
    assert!(md.contains(&format!("- Tasks: tests ×{}", a["tasks"]["tests"])));
    assert!(md.contains(&format!("- Sources: codex ×{}", a["sources"]["codex"])));
    let week = store.run(&["recap", "--week", "--markdown"]);
    assert_eq!(week, store.run(&["recap", "--markdown", "--week"]));
    assert!(week.starts_with("# Weekly recap") && week.contains(" through "));
    assert!(week.find("## /demo").unwrap() < week.find("## /past").unwrap());
    let yesterday = store.run(&["recap", "--markdown", "--yesterday"]);
    assert!(yesterday.contains("## /past") && !yesterday.contains("/demo"));
}

#[test]
fn recap_markdown_escapes_folder_labels_and_rejects_conflicting_flags() {
    let store = Store::new("recap-label");
    store.run(&["recap"]);
    store
        .db()
        .execute(
            "INSERT INTO sessions(cwd,started_at) VALUES(?1,datetime('now'))",
            ["/a*[b](c)|`d`<e>&_~\\\r\n# fake"],
        )
        .unwrap();
    let md = store.run(&["recap", "--markdown"]);
    assert!(
        md.contains(r"## /a\*\[b\]\(c\)\|\`d\`\<e\>\&\_\~\\\r\n\# fake"),
        "{md}"
    );
    assert!(!md.contains("\n# fake"));
    for other in ["--markdown", "--json"] {
        let out = store
            .cmd(env!("CARGO_BIN_EXE_mw"))
            .args(["recap", "--markdown", other])
            .output()
            .unwrap();
        assert!(!out.status.success() && out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("usage: mw recap"));
    }
}
