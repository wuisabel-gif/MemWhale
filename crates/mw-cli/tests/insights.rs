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
fn recap_week_includes_today_and_six_previous_local_dates() {
    for attempt in 0..2 {
        let store = Store::new("recap-week");
        store.run(&["recap"]);
        let today = chrono::Local::now().date_naive();
        store.db().execute_batch(
            "INSERT INTO command_runs(command,argv_json,cwd,exit_code,created_at) VALUES
             ('git','[]','/last-week',0,datetime('now','localtime','start of day','-7 days','+12 hours','utc')),
             ('git','[]','/first-day',0,datetime('now','localtime','start of day','-6 days','+12 hours','utc')),
             ('git','[]','/today',0,datetime('now','localtime','start of day','+12 hours','utc')),
             ('git','[]','/tomorrow',0,datetime('now','localtime','start of day','+1 day','+12 hours','utc'));",
        ).unwrap();
        let week = store.run(&["recap", "--week"]);
        // Retry with fresh rows if local midnight fell between seeding and recap.
        if attempt == 0 && chrono::Local::now().date_naive() != today {
            continue;
        }
        assert!(week.contains("/first-day"), "{week}");
        assert!(week.contains("/today"), "{week}");
        assert!(!week.contains("/last-week"), "{week}");
        assert!(!week.contains("/tomorrow"), "{week}");
        return;
    }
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
fn health_json_preserves_conflict_identity_after_review() {
    const A: (i64, i64) = (3_000_000_001, 3_000_000_002);
    const B: (i64, i64) = (3_000_000_003, 3_000_000_004);
    let store = Store::new("health-conflict-identity");
    store.run(&["health"]);
    let db = store.db();
    db.execute_batch(
        "INSERT INTO bookmarks(label,created_at,approved) VALUES
        ('cargo build release','2020-01-01T00:00:00Z',1),
        ('never cargo build release','2020-01-01T00:00:00Z',1),
        ('ocean harbor lantern','2020-01-01T00:00:00Z',1),
        ('never ocean harbor lantern','2020-01-01T00:00:00Z',1);",
    )
    .unwrap();
    let conflicts = || {
        let output = store.run(&["health", "--json"]);
        let markers = "cargo build release ocean harbor lantern never";
        let leaked = markers.split(' ').any(|word| output.contains(word));
        assert!(!leaked, "health JSON exposed note text");
        let report: Value = serde_json::from_str(&output).unwrap();
        let mut rows = Vec::new();
        for row in report["conflicts"].as_array().unwrap() {
            let id = |key: &str| row[key].as_i64().unwrap();
            let status = row["status"].as_str().unwrap().to_string();
            let flag = row.get("flag_id").expect("missing flag_id");
            let flag_id = (!flag.is_null()).then(|| flag.as_i64().unwrap());
            rows.push(((id("left_id"), id("right_id")), status, flag_id));
        }
        rows.sort();
        rows
    };
    let persisted = |(lo, hi): (i64, i64)| -> (i64, String) {
        db.query_row(
            "SELECT id,status FROM contradiction_flags
            WHERE left_memory_id=?1 AND right_memory_id=?2",
            [lo, hi],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap()
    };

    let expected = [A, B].map(|pair| (pair, "possible".to_string(), None));
    assert_eq!(conflicts(), expected);

    // Register in reverse so flag ids cannot be inferred from pair order.
    for (lo, hi) in [B, A] {
        store.run(&["contradictions", &lo.to_string(), &hi.to_string()]);
    }
    let (a_flag, _) = persisted(A);
    let (b_flag, _) = persisted(B);
    assert_ne!(a_flag, b_flag);
    store.run(&["contradictions", "confirm", &a_flag.to_string()]);
    store.run(&["contradictions", "reject", &b_flag.to_string()]);
    assert_eq!(persisted(A), (a_flag, "confirmed".to_string()));
    assert_eq!(persisted(B), (b_flag, "rejected".to_string()));

    let expected = [(A, "confirmed".to_string(), Some(a_flag))];
    assert_eq!(conflicts(), expected);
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
        .env_remove("PI_CODING_AGENT_DIR")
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

#[test]
fn recap_project_filters_exact_name_across_text_json_and_markdown() {
    let store = Store::new("recap-project");
    store.run(&["recap"]);
    store
        .db()
        .execute_batch(
            r#"
            -- Sessions: explicit column, notes tag, repository_name fallback, demo-old, and unassigned.
            INSERT INTO sessions(id, cwd, started_at, project, notes, repository_name) VALUES
                (1, '/work/demo', datetime('now'), 'demo', '', NULL),
                (2, '/work/demo', datetime('now'), NULL, 'env:dev project:demo', NULL),
                (3, '/work/demo-repo', datetime('now'), NULL, '', 'demo'),
                (4, '/work/demo', datetime('now'), 'demo-old', 'project:demo-old', 'demo'),
                (5, '/work/unassigned', datetime('now'), NULL, '', NULL);

            -- Agent turns: numeric IDs in a shared folder must not inherit unrelated session projects.
            INSERT INTO agent_turns(session_id, ts, direction, text, cwd) VALUES
                ('1', datetime('now'), 'user', 'SECRET_DEMO_TURN', '/work/demo'),
                ('2', datetime('now'), 'agent', 'SECRET_DEMO_TURN_2', '/work/demo'),
                ('external-uuid', datetime('now'), 'user', 'SECRET_DEMO_REPO_TURN', '/work/demo-repo'),
                ('4', datetime('now'), 'user', 'SECRET_OLD_TURN', '/work/demo'),
                ('5', datetime('now'), 'user', 'SECRET_UNASSIGNED_TURN', '/work/unassigned'),
                ('999', datetime('now'), 'user', 'SECRET_ORPHAN_TURN', '/work/demo'),
                ('1extra', datetime('now'), 'user', 'SECRET_PREFIX_ID_TURN', '/work/demo');

            -- Commands: explicit project:<name> tag wins over repository_name; fallback to repository_name; unassigned excluded.
            INSERT INTO command_runs(command, argv_json, cwd, exit_code, notes, created_at, agent, repository_name) VALUES
                ('cargo', '["cargo","test","SECRET_ARG"]', '/work/demo', 1, 'project:demo', datetime('now'), 'codex', 'demo-old'),
                ('git status', '[]', '/work/demo-repo', 0, '', datetime('now'), 'claude', 'demo'),
                ('cargo build', '[]', '/work/demo', 0, 'project:demo-old', datetime('now'), 'codex', 'demo'),
                ('pytest', '[]', '/work/unassigned', 1, '', datetime('now'), NULL, NULL);
            "#,
        )
        .unwrap();

    // Exact match for `demo`: excludes `demo-old` and unassigned rows even in the same folder.
    let demo_json = recap_json(&store, &["recap", "--project", "demo", "--json"]);
    let demo_json_text = demo_json.to_string();
    assert!(!demo_json_text.contains("SECRET"), "{demo_json_text}");
    assert_eq!(demo_json["project"], "demo", "{demo_json}");
    assert_eq!(
        demo_json["folders"],
        json!([
            {
                "folder": "/work/demo",
                "sessions": 2,
                "turns": 0,
                "commands": 1,
                "failures": 1,
                "sources": {"codex": 1},
                "tasks": {"tests": 1}
            },
            {
                "folder": "/work/demo-repo",
                "sessions": 1,
                "turns": 1,
                "commands": 1,
                "failures": 0,
                "sources": {"claude": 1},
                "tasks": {"version control": 1}
            }
        ]),
        "{demo_json}"
    );
    // Optional `project:` prefix normalizes to the same exact project name.
    assert_eq!(
        recap_json(&store, &["recap", "--json", "--project", "project:demo"]),
        demo_json
    );

    // Default text output matches JSON counts and excludes other projects/unassigned folders.
    let demo_text = store.run(&["recap", "--project", "demo"]);
    assert!(
        demo_text.starts_with(&format!(
            "Daily recap · {} · project demo · local time",
            demo_json["start"].as_str().unwrap()
        )),
        "{demo_text}"
    );
    assert!(
        demo_text
            .contains("/work/demo\n  Sessions started 2 · Agent turns 0 · Commands 1 · Failed 1"),
        "{demo_text}"
    );
    assert!(
        demo_text.contains(
            "/work/demo-repo\n  Sessions started 1 · Agent turns 1 · Commands 1 · Failed 0"
        ),
        "{demo_text}"
    );
    assert!(
        !demo_text.contains("/work/unassigned")
            && !demo_text.contains("demo-old")
            && !demo_text.contains("SECRET"),
        "{demo_text}"
    );

    // Markdown output also matches JSON counts and carries the project in its heading.
    let demo_md = store.run(&["recap", "--markdown", "--project", "demo"]);
    assert!(
        demo_md.starts_with(&format!(
            "# Daily recap · {} · project demo · local time",
            demo_json["start"].as_str().unwrap()
        )),
        "{demo_md}"
    );
    assert!(
        demo_md.contains(
            "## /work/demo\n\n- Sessions started 2 · Agent turns 0 · Commands 1 · Failed 1"
        ),
        "{demo_md}"
    );
    assert!(
        demo_md.contains(
            "## /work/demo-repo\n\n- Sessions started 1 · Agent turns 1 · Commands 1 · Failed 0"
        ),
        "{demo_md}"
    );
    assert!(
        !demo_md.contains("/work/unassigned") && !demo_md.contains("SECRET"),
        "{demo_md}"
    );

    // Exact match for `demo-old` sees only its own activity.
    let old_json = recap_json(&store, &["recap", "--project", "demo-old", "--json"]);
    assert_eq!(old_json["project"], "demo-old");
    assert_eq!(
        old_json["folders"],
        json!([{
            "folder": "/work/demo",
            "sessions": 1,
            "turns": 0,
            "commands": 1,
            "failures": 0,
            "sources": {"codex": 1},
            "tasks": {"builds": 1}
        }]),
        "{old_json}"
    );

    // Unfiltered recap preserves all projects and unassigned activity and omits the JSON project field.
    let all_json = recap_json(&store, &["recap", "--json"]);
    assert!(all_json.get("project").is_none(), "{all_json}");
    let all_folders = all_json["folders"].as_array().unwrap();
    assert_eq!(all_folders.len(), 3, "{all_json}");
    let work_demo = all_folders
        .iter()
        .find(|f| f["folder"] == "/work/demo")
        .unwrap();
    assert_eq!(work_demo["sessions"], 3);
    assert_eq!(work_demo["turns"], 5);
    assert_eq!(work_demo["commands"], 2);
    let unassigned = all_folders
        .iter()
        .find(|f| f["folder"] == "/work/unassigned")
        .unwrap();
    assert_eq!(unassigned["sessions"], 1);
    assert_eq!(unassigned["turns"], 1);
    assert_eq!(unassigned["commands"], 1);
}

#[test]
fn recap_project_supports_yesterday_week_and_empty_project() {
    let store = Store::new("recap-project-periods");
    store.run(&["recap"]);
    store
        .db()
        .execute_batch(
            r#"
            INSERT INTO sessions(id, cwd, started_at, project, notes) VALUES
                (10, '/work/demo', datetime('now','localtime','-1 day','start of day','+12 hours','utc'), 'demo', ''),
                (11, '/work/old', datetime('now','localtime','-1 day','start of day','+12 hours','utc'), 'demo-old', '');
            -- Today's command identifies the project for today's turn.
            INSERT INTO agent_turns(session_id, ts, direction, text, cwd) VALUES
                ('10', datetime('now'), 'user', 'today follow-up', '/work/demo'),
                ('10', datetime('now','localtime','-1 day','start of day','+13 hours','utc'), 'agent', 'yesterday reply', '/work/demo'),
                ('11', datetime('now','localtime','-1 day','start of day','+13 hours','utc'), 'agent', 'old reply', '/work/old');
            INSERT INTO command_runs(command, argv_json, cwd, exit_code, notes, created_at, agent) VALUES
                ('cargo test', '[]', '/work/demo', 0, 'project:demo', datetime('now','localtime','-1 day','start of day','+12 hours','utc'), 'codex'),
                ('git status', '[]', '/work/demo', 0, 'project:demo', datetime('now'), 'codex'),
                ('pytest', '[]', '/work/old', 0, 'project:demo-old', datetime('now','localtime','-1 day','start of day','+12 hours','utc'), 'codex');
            "#,
        )
        .unwrap();

    // Today sees only today's turn and today's command for `demo`.
    let today = recap_json(&store, &["recap", "--project", "demo", "--json"]);
    assert_eq!(
        today["folders"],
        json!([{
            "folder": "/work/demo",
            "sessions": 0,
            "turns": 1,
            "commands": 1,
            "failures": 0,
            "sources": {"codex": 1},
            "tasks": {"version control": 1}
        }]),
        "{today}"
    );

    // Yesterday sees session 10, yesterday's turn, and yesterday's command for `demo` only.
    let yesterday = recap_json(
        &store,
        &["recap", "--yesterday", "--project", "demo", "--json"],
    );
    assert_eq!(
        yesterday["folders"],
        json!([{
            "folder": "/work/demo",
            "sessions": 1,
            "turns": 1,
            "commands": 1,
            "failures": 0,
            "sources": {"codex": 1},
            "tasks": {"tests": 1}
        }]),
        "{yesterday}"
    );
    let yesterday_text = store.run(&["recap", "--project", "demo", "--yesterday"]);
    assert!(
        yesterday_text.contains("Sessions started 1 · Agent turns 1 · Commands 1 · Failed 0"),
        "{yesterday_text}"
    );
    assert!(!yesterday_text.contains("/work/old"), "{yesterday_text}");

    // Week combines both days for `demo`, regardless of flag order.
    let week_a = recap_json(&store, &["recap", "--week", "--project", "demo", "--json"]);
    let week_b = recap_json(&store, &["recap", "--project", "demo", "--json", "--week"]);
    assert_eq!(week_a, week_b);
    assert_eq!(
        week_a["folders"],
        json!([{
            "folder": "/work/demo",
            "sessions": 1,
            "turns": 2,
            "commands": 2,
            "failures": 0,
            "sources": {"codex": 2},
            "tasks": {"tests": 1, "version control": 1}
        }]),
        "{week_a}"
    );
    let week_text = store.run(&["recap", "--week", "--project", "demo"]);
    assert!(
        week_text.contains("Weekly recap ·") && week_text.contains("· project demo · local time"),
        "{week_text}"
    );
    assert!(
        week_text.contains("Sessions started 1 · Agent turns 2 · Commands 2 · Failed 0"),
        "{week_text}"
    );

    // A project with no matching activity returns an empty report across all formats.
    let empty_json = recap_json(&store, &["recap", "--project", "empty-proj", "--json"]);
    assert_eq!(empty_json["project"], "empty-proj");
    assert_eq!(empty_json["folders"], json!([]));
    let empty_text = store.run(&["recap", "--project", "empty-proj"]);
    assert!(
        empty_text.contains("No activity recorded for project empty-proj in this period."),
        "{empty_text}"
    );
    let empty_md = store.run(&["recap", "--markdown", "--project", "empty-proj"]);
    assert!(
        empty_md.contains("# Daily recap ·")
            && empty_md.contains("· project empty-proj · local time")
            && empty_md.contains("No activity recorded for project empty-proj in this period."),
        "{empty_md}"
    );
}

#[test]
fn recap_project_rejects_missing_empty_duplicate_values_and_escapes_markdown() {
    let store = Store::new("recap-project-errors");
    store.run(&["recap"]);
    for bad in [
        vec!["recap", "--project"],
        vec!["recap", "--json", "--project"],
        vec!["recap", "--project", ""],
        vec!["recap", "--project", "   "],
        vec!["recap", "--project", "project:"],
        vec!["recap", "--project", "--json"],
        vec!["recap", "--project", "--week"],
        vec!["recap", "--project", "demo", "--project", "demo-old"],
    ] {
        let out = store
            .cmd(env!("CARGO_BIN_EXE_mw"))
            .args(&bad)
            .output()
            .unwrap();
        assert!(
            !out.status.success() && out.stdout.is_empty(),
            "expected failure for {bad:?}, got {out:?}"
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("usage: mw recap"), "{bad:?}: {stderr}");
    }

    let md = store.run(&["recap", "--markdown", "--project", "demo*[1]"]);
    assert!(md.contains(r"project demo\*\[1\]"), "{md}");
}

#[test]
fn prompt_polishes_text_and_piped_code_without_accessing_a_store() {
    let store = Store::new("prompt");
    assert_eq!(
        store.run(&[
            "prompt",
            "hey, can u pls figure out why the tests keep failing"
        ]),
        "Investigate why the tests keep failing.\n"
    );
    let mut child = store
        .cmd(env!("CARGO_BIN_EXE_mw"))
        .args(["prompt", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let code = "src/main.rs without changing `--dry-run`\n```sh\nmake test\n```";
    writeln!(child.stdin.take().unwrap(), "pls take a look at {code}").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("Review {code}\n")
    );
    assert_eq!(store.run(&["prompt", "--", "--memory"]), "--memory\n");
    for bad in ["  ", "--unknown"] {
        let out = store
            .cmd(env!("CARGO_BIN_EXE_mw"))
            .args(["prompt", bad])
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("usage: mw prompt"));
    }
    assert!(!store.0.join("data").exists());
}

#[test]
fn prompt_reports_the_size_limit_when_input_is_truncated_mid_character() {
    let store = Store::new("prompt-size-limit");
    let mut input = vec![b'x'; 64 * 1024];
    input.extend_from_slice("猫".as_bytes());
    let mut child = store
        .cmd(env!("CARGO_BIN_EXE_mw"))
        .args(["prompt", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("prompt exceeds the 64 KiB standard input limit"),
        "{stderr}"
    );
    assert!(!stderr.contains("UTF-8"), "{stderr}");
    assert!(!store.0.join("data").exists());
}

#[test]
fn prompt_accepts_input_that_fits_exactly() {
    let store = Store::new("prompt-exact-limit");
    let mut multibyte = vec![b'x'; 64 * 1024 - "猫".len()];
    multibyte.extend_from_slice("猫".as_bytes());
    for input in [vec![b'x'; 64 * 1024], multibyte] {
        let mut child = store
            .cmd(env!("CARGO_BIN_EXE_mw"))
            .args(["prompt", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(&input).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "{out:?}");
        let mut expected = input;
        expected.push(b'\n');
        assert_eq!(out.stdout, expected);
    }
    assert!(!store.0.join("data").exists());
}

#[test]
fn prompt_rejects_malformed_utf8_within_the_limit() {
    let store = Store::new("prompt-invalid-utf8");
    let mut child = store
        .cmd(env!("CARGO_BIN_EXE_mw"))
        .args(["prompt", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"ok\xE7").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(stderr.contains("valid UTF-8"), "{stderr}");
    assert!(!stderr.contains("64 KiB"), "{stderr}");
    assert!(!store.0.join("data").exists());
}

#[test]
fn prompt_memory_only_adds_matching_approved_repository_lessons() {
    let store = Store::new("prompt-scope");
    let repo = store.0.join("repo");
    std::fs::create_dir(&repo).unwrap();
    assert!(Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .status()
        .unwrap()
        .success());
    let prompt = |args: &[&str]| {
        let out = store
            .cmd(env!("CARGO_BIN_EXE_mw"))
            .current_dir(&repo)
            .env_remove("MEMORYWHALE_NO_REDACT")
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let plain = "Review the parser.\n";
    assert_eq!(prompt(&["prompt", "--memory", "review the parser"]), plain);
    assert!(!store.0.join("data").exists());
    store.run(&["health"]);
    let db = store.db();
    for (label, path, approved) in [
        ("Parser expects UTF-8 token=notarealtoken", &repo, 1),
        ("Parser in another repo", &store.0, 1),
        ("Parser pending approval", &repo, 0),
        ("Rebuild the dashboard", &repo, 1),
        ("Compile Rust with stable", &repo, 1),
        ("Compile release builds", &repo, 1),
        ("Compile dependencies first", &repo, 1),
        ("Compile from the project root", &repo, 1),
    ] {
        db.execute(
            "INSERT INTO bookmarks(label,cwd,approved,created_at) VALUES (?1,?2,?3,datetime('now'))",
            rusqlite::params![label, path.to_string_lossy(), approved],
        ).unwrap();
    }
    let version = || {
        db.query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    let before = version();
    assert_eq!(prompt(&["prompt", "review the parser"]), plain);
    let draft = prompt(&["prompt", "--memory", "review the parser"]);
    assert!(draft.starts_with(plain));
    assert!(draft.contains("Parser expects UTF-8"), "{draft}");
    assert!(!draft.contains("notarealtoken"));
    let raw = store
        .cmd(env!("CARGO_BIN_EXE_mw"))
        .current_dir(&repo)
        .env("MEMORYWHALE_NO_REDACT", "1")
        .args(["prompt", "--memory", "parser"])
        .output()
        .unwrap();
    assert!(!raw.status.success());
    assert!(raw.stdout.is_empty());
    assert!(
        !draft.contains("another repo")
            && !draft.contains("pending")
            && !draft.contains("dashboard")
    );
    assert_eq!(
        prompt(&["prompt", "--memory", "check networking"]),
        "Check networking.\n"
    );
    let ranked = prompt(&["prompt", "--memory", "compile Rust"]);
    let labels = ranked
        .lines()
        .filter(|line| line.starts_with("- #"))
        .collect::<Vec<_>>();
    assert_eq!(labels.len(), 3, "{ranked}");
    assert!(labels[0].contains("Compile Rust with stable"));
    assert!(labels[1].contains("Compile from the project root"));
    assert!(labels[2].contains("Compile dependencies first"));
    assert_eq!(version(), before);
}

#[test]
fn prompt_teaches_in_the_input_language_and_keeps_stdout_clean() {
    let store = Store::new("prompt-explain");
    for (source, polished, term, meaning) in [
        (
            "¿Podemos revisar los pasos que siguen?",
            "¿Podemos revisar los próximos pasos?",
            "los pasos que siguen → los próximos pasos",
            "Los próximos pasos son",
        ),
        (
            "请把背景弄模糊，保留原色。",
            "请让背景虚化，保留原色。",
            "把背景弄模糊 → 让背景虚化",
            "背景虚化是",
        ),
        (
            "I need a rough drawing of the page layout.",
            "I need a wireframe.",
            "a rough drawing of the page layout → a wireframe",
            "wireframe",
        ),
    ] {
        for explain in [false, true] {
            let mut cmd = store.cmd(env!("CARGO_BIN_EXE_mw"));
            cmd.arg("prompt");
            if explain {
                cmd.arg("--explain");
            }
            let out = cmd.arg(source).output().unwrap();
            assert!(out.status.success(), "{out:?}");
            assert_eq!(
                String::from_utf8(out.stdout).unwrap(),
                format!("{polished}\n")
            );
            let notes = String::from_utf8(out.stderr).unwrap();
            if explain {
                assert!(notes.contains(term) && notes.contains(meaning), "{notes}");
            } else {
                assert!(notes.is_empty(), "{notes}");
            }
        }
    }
    assert!(!store.0.join("data").exists());
}

#[test]
fn prompt_only_remembers_explicit_vocabulary() {
    let store = Store::new("prompt-personal");
    let list = || store.run(&["prompt", "--vocabulary"]);
    assert_eq!(list(), "");
    for wrong in [
        vec!["--model", "--memory", "hello"],
        vec!["--model", "example:cloud", "hello"],
        vec!["--teach", "pronto", "en breve"],
        vec!["--teach", "pronto", "en breve", "dos\nlíneas"],
        vec!["--forget", "pronto"],
    ] {
        let out = store
            .cmd(env!("CARGO_BIN_EXE_mw"))
            .arg("prompt")
            .args(wrong)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{out:?}");
        assert!(out.stdout.is_empty());
    }
    assert!(!store.0.join("data").exists());

    store.run(&["prompt", "--teach", "pronto", "en breve", "Dentro de poco."]);
    assert_eq!(
        store.run(&["prompt", "Te llamo pronto."]),
        "Te llamo en breve.\n"
    );
    store.run(&["prompt", "--teach", "PRONTO", "en breve", "En poco tiempo."]);
    assert_eq!(list(), "PRONTO → en breve  En poco tiempo.\n");
    assert_eq!(
        store.run(&["prompt", "Te llamo pronto. Deja `pronto` intacto."]),
        "Te llamo en breve. Deja `pronto` intacto.\n"
    );
    assert!(!store.0.join("data/memorywhale.sqlite3").exists());
    store.run(&["prompt", "--forget", "pronto"]);
    assert_eq!(list(), "");
    assert_eq!(
        store.run(&["prompt", "Te llamo pronto."]),
        "Te llamo pronto.\n"
    );
}

fn prompt_input(store: &Store, args: &[&str], answers: &str) -> (String, String) {
    let mut child = store
        .cmd(env!("CARGO_BIN_EXE_mw"))
        .arg("prompt")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(answers.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn prompt_examples_lookup_and_language_practice_are_read_only() {
    let store = Store::new("prompt-read-only");
    let (draft, notes) = prompt_input(
        &store,
        &["--examples", "¿Podemos revisar los pasos que siguen?"],
        "",
    );
    assert_eq!(draft, "¿Podemos revisar los próximos pasos?\n");
    assert!(notes.contains("acordemos los próximos pasos"));
    assert_eq!(store.run(&["prompt", "--lookup", "PRO\u{301}XIMOS"]), notes);
    let chinese = store.run(&["prompt", "--lookup", "--language", "zh"]);
    assert!(chinese.contains("拍人像时"));
    assert!(!chinese.contains("wireframe"));
    let (quiz, _) = prompt_input(&store, &["--practice", "--language", "ja"], ":q\n");
    assert!(quiz.contains("Question 1 of 5"));
    assert!(quiz.contains("____"));
    assert!(quiz.ends_with("No answers yet.\n"));
    let (quiz, _) = prompt_input(&store, &["--practice", "wireframe"], "\nWireframe\n");
    assert!(quiz.contains("We sketched ____"));
    assert!(quiz.ends_with("First try 0/1\nRetry 1/1\n"));
    for args in [
        &["--lookup", "--language", "xx"][..],
        &["--lookup", "  "],
        &["--practice", "no-such-term"],
        &["--learn", "-"],
        &["--learn"],
    ] {
        let out = store
            .cmd(env!("CARGO_BIN_EXE_mw"))
            .arg("prompt")
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{args:?}");
        assert!(out.stdout.is_empty());
    }
    assert!(!store.0.join("data").exists());
}

#[test]
fn prompt_export_rejects_unsafe_or_unknown_requests_before_rendering() {
    let store = Store::new("prompt-export");
    let original = store.0.join("keep.png");
    std::fs::write(&original, b"keep this").unwrap();
    for (args, message) in [
        (
            &["--explain-to", "keep.png", "wireframe"][..],
            "already exists",
        ),
        (&["--explain-to", "new.pdf", "wireframe"], ".pptx"),
        (
            &["--explain-to", "new.png", "--memory", "wireframe"],
            "--memory",
        ),
        (
            &["--learn", "--explain-to", "new.png", "wireframe"],
            "--learn",
        ),
        (&["--explain-to", "new.png", "absent term"], "--model"),
        (
            &["--explain-to", "new.png", "--model", "remote:cloud", "why?"],
            "local Ollama",
        ),
    ] {
        let out = store
            .cmd(env!("CARGO_BIN_EXE_mw"))
            .current_dir(&store.0)
            .arg("prompt")
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains(message),
            "{out:?}"
        );
        assert!(out.stdout.is_empty());
        assert_eq!(std::fs::read(&original).unwrap(), b"keep this");
        assert_eq!(std::fs::read_dir(&store.0).unwrap().count(), 1);
    }
}

#[test]
fn prompt_learn_only_saves_selected_terms_and_preserves_personal_choices() {
    let store = Store::new("prompt-learn");
    let question = "A rough drawing of the page layout and a view from above for Project Pine.";
    for input in ["", "\n\n", "q\n"] {
        prompt_input(&store, &["--learn", question], input);
        assert!(!store.0.join("data").exists());
    }
    let (draft, notes) = prompt_input(&store, &["--learn", question], "y\nn\n");
    assert_eq!(draft, "A wireframe and a top-down view for Project Pine.\n");
    assert!(notes.contains("Saved."));
    let saved = store.run(&["prompt", "--vocabulary"]);
    assert_eq!(saved.lines().count(), 1);
    assert!(saved.contains("→ a wireframe"));
    assert!(!saved.contains("Pine"));
    let (quiz, _) = prompt_input(&store, &["--practice"], "wireframe\n");
    assert!(quiz.ends_with("First try 1/1\n"));
    store.run(&[
        "prompt",
        "--teach",
        "a rough drawing of the page layout",
        "a layout sketch",
        "A simple outline.",
    ]);
    let (_, notes) = prompt_input(
        &store,
        &["--learn", "A rough drawing of the page layout."],
        "yes\n",
    );
    assert!(notes.contains("Already saved"));
    let hits = store.run(&["prompt", "--lookup", "rough drawing"]);
    assert!(hits.contains("a layout sketch"));
    assert!(!hits.contains("wireframe"));
    assert_eq!(store.run(&["prompt", "--lookup", "simple outline"]), hits);
    store.run(&["prompt", "--teach", "--fix", "repair", "Correct an error."]);
    assert!(store
        .run(&["prompt", "--lookup", "--", "--fix"])
        .contains("→ repair"));
    assert!(!store.0.join("data/memorywhale.sqlite3").exists());
}
