#![cfg(windows)]
//! `mw integrate codex|gemini|cursor --capture` on native Windows, where each
//! client runs a hook's command with PowerShell (`-Command`). Every test uses
//! a temporary HOME and data directory, never the real profile.

use serde_json::{json, Value};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A name PowerShell would misread if quoting were wrong: a space, a plain
/// and a curly apostrophe, a subexpression, and a variable.
const HOSTILE: &str = "store ' \u{2019} $(New-Item CONFIG_SHOULD_NOT_RUN) $HOME";

struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "mw-win-capture-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }

    fn mw(&self, client: &str, data: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_mw"))
            .args(["integrate", client, "--capture"])
            .args(args)
            .env("HOME", &self.0)
            .env("USERPROFILE", &self.0)
            .env("MEMORYWHALE_DATA_DIR", data)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }

    fn doc(&self, file: &str) -> Value {
        serde_json::from_slice(&fs::read(self.0.join(file)).unwrap()).unwrap()
    }

    /// Run `command` the way Codex, Gemini CLI, and Cursor do on Windows,
    /// with `event` on stdin, and no data directory in the environment, so
    /// only the command itself can point at the store.
    fn run_hook(&self, command: &str, event: &Value) -> Output {
        let mut child = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", command])
            .env_remove("MEMORYWHALE_DATA_DIR")
            .env("HOME", &self.0)
            .env("USERPROFILE", &self.0)
            .current_dir(&self.0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(event.to_string().as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }

    fn recorded(&self, data: &Path, agent: &str) -> Vec<(String, Option<i64>)> {
        let conn = rusqlite::Connection::open(data.join("memorywhale.sqlite3")).unwrap();
        let mut stmt = conn
            .prepare("SELECT command, exit_code FROM command_runs WHERE agent = ?1 ORDER BY id")
            .unwrap();
        stmt.query_map([agent], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ok(o: Output) {
    assert!(
        o.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
}

fn bad(o: Output) {
    assert!(
        !o.status.success(),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
}

#[test]
fn codex_capture_installs_a_powershell_command_checks_and_reverts() {
    let s = Sandbox::new();
    let data = s.0.join("data");
    let data = data.to_str().unwrap();
    let path = ".codex/hooks.json";
    let user = json!({"hooks": {"PostToolUse": [
        {"matcher": "apply_patch", "hooks": [{"type": "command", "command": "echo mine"}]}
    ]}});
    fs::create_dir_all(s.0.join(".codex")).unwrap();
    fs::write(s.0.join(path), serde_json::to_vec(&user).unwrap()).unwrap();

    bad(s.mw("codex", data, &["--check"]));
    ok(s.mw("codex", data, &[]));
    let doc = s.doc(path);
    let groups = doc["hooks"]["PostToolUse"].as_array().unwrap();
    assert_eq!(groups[0], user["hooks"]["PostToolUse"][0]);
    let command = groups[1]["hooks"][0]["command"].as_str().unwrap();
    assert!(
        command.starts_with(&format!("$env:MEMORYWHALE_DATA_DIR='{data}'; & '")),
        "{command}"
    );
    assert!(
        command.ends_with("mw-remember.exe' --from-hook codex"),
        "{command}"
    );
    let before = doc["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(
        before.ends_with("mw-remember.exe' --before-hook codex"),
        "{before}"
    );

    ok(s.mw("codex", data, &["--check"]));
    ok(s.mw("codex", data, &[]));
    assert_eq!(s.doc(path), doc, "reinstall is a no-op");
    ok(s.mw("codex", data, &["--revert"]));
    assert_eq!(s.doc(path), user);
}

#[test]
fn installed_codex_hook_records_through_powershell_into_a_hostile_store_path() {
    let s = Sandbox::new();
    // Relative, so the installer anchors it to the folder it ran in.
    ok(s.mw("codex", HOSTILE, &[]));
    let doc = s.doc(".codex/hooks.json");
    let command = doc["hooks"]["PostToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    let event = json!({
        "session_id": "s1", "cwd": s.0, "hook_event_name": "PostToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": "New-Item RECORDED_COMMAND_SHOULD_NOT_RUN"},
        "tool_response": {"exit_code": 3, "stdout": "fixture", "stderr": ""}
    });
    let result = s.run_hook(command, &event);
    ok(result);
    assert!(!s.0.join("CONFIG_SHOULD_NOT_RUN").exists());
    assert!(!s.0.join("RECORDED_COMMAND_SHOULD_NOT_RUN").exists());
    assert_eq!(
        s.recorded(&s.0.join(HOSTILE), "codex"),
        vec![(
            "New-Item RECORDED_COMMAND_SHOULD_NOT_RUN".to_string(),
            Some(3)
        )]
    );
}

#[test]
fn installed_gemini_hook_records_through_powershell() {
    let s = Sandbox::new();
    let data = s.0.join("data");
    ok(s.mw("gemini", data.to_str().unwrap(), &[]));
    let doc = s.doc(".gemini/settings.json");
    let command = doc["hooks"]["AfterTool"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(
        command.starts_with("$env:MEMORYWHALE_DATA_DIR='"),
        "{command}"
    );
    // Gemini CLI appends this to every PowerShell hook command.
    let command = format!("{command}; if ($LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}");
    let event = json!({
        "hook_event_name": "AfterTool", "cwd": s.0, "tool_name": "run_shell_command",
        "tool_input": {"command": "cargo test"},
        "tool_response": {"llmContent": "Output: failed\nExit Code: 101"}
    });
    ok(s.run_hook(&command, &event));
    assert_eq!(
        s.recorded(&data, "gemini"),
        vec![("cargo test".to_string(), Some(101))]
    );
}

#[test]
fn cursor_capture_writes_a_powershell_command_and_reverts() {
    let s = Sandbox::new();
    let data = s.0.join("data");
    let data = data.to_str().unwrap();
    ok(s.mw("cursor", data, &[]));
    let doc = s.doc(".cursor/hooks.json");
    let command = doc["hooks"]["postToolUse"][0]["command"].as_str().unwrap();
    assert!(command.contains("; & '"), "{command}");
    assert!(
        command.ends_with("mw-remember.exe' --from-hook cursor"),
        "{command}"
    );
    ok(s.mw("cursor", data, &["--check"]));
    ok(s.mw("cursor", data, &["--revert"]));
    assert!(s.doc(".cursor/hooks.json")["hooks"]
        .as_object()
        .unwrap()
        .is_empty());
}
