//! Integration tests for `mw integrate pi` against isolated temporary homes.

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};

use serde_json::{json, Value};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "mw-pi-integrate-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(fs::canonicalize(dir).unwrap())
    }

    fn mw(&self, args: &[&str]) -> Command {
        assert!(Path::new(env!("CARGO_BIN_EXE_mw-mcp")).is_file());
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_mw"));
        cmd.args(args)
            .env("HOME", &self.0)
            .env_remove("PI_CODING_AGENT_DIR")
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("RHO_HOME")
            .env_remove("HERMES_HOME")
            .env("MEMORYWHALE_DATA_DIR", self.0.join("data"))
            .env("PATH", "")
            .current_dir(&self.0);
        cmd
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut full = vec!["integrate", "pi"];
        full.extend_from_slice(args);
        self.mw(&full).output().unwrap()
    }

    fn run_in(&self, pi_dir: &Path, args: &[&str]) -> Output {
        let mut full = vec!["integrate", "pi"];
        full.extend_from_slice(args);
        self.mw(&full)
            .env("PI_CODING_AGENT_DIR", pi_dir)
            .output()
            .unwrap()
    }

    fn pi_dir(&self) -> PathBuf {
        self.0.join(".pi/agent")
    }
    fn mcp_path(&self) -> PathBuf {
        self.pi_dir().join("mcp.json")
    }
    fn ext_path(&self) -> PathBuf {
        self.pi_dir().join("extensions/memorywhale.ts")
    }
    fn ext_owner(&self) -> PathBuf {
        self.pi_dir().join(".memorywhale-pi-extension-owner.json")
    }
    fn mcp_owner(&self) -> PathBuf {
        PathBuf::from(format!(
            "{}.memorywhale-mcp-owner.json",
            self.mcp_path().display()
        ))
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ok(output: Output) -> String {
    assert!(
        output.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn bad(output: Output) -> String {
    assert!(
        !output.status.success(),
        "expected failure, stdout={}",
        String::from_utf8_lossy(&output.stdout)
    );
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn expected_extension() -> String {
    include_str!("../integrate/pi/memorywhale.ts").replace("\r\n", "\n")
}

#[test]
fn fresh_mcp_install_idempotent_reinstall_preserves_other_servers_and_reverts() {
    let sb = Sandbox::new();
    let mcp = sb.mcp_path();
    fs::create_dir_all(mcp.parent().unwrap()).unwrap();
    fs::write(
        &mcp,
        serde_json::to_vec_pretty(&json!({
            "$schema": "https://pi.dev/schemas/mcp.schema.json",
            "mcpServers": { "other": { "command": "other-mcp", "args": ["--flag"] } }
        }))
        .unwrap(),
    )
    .unwrap();

    let out = ok(sb.run(&[]));
    assert!(out.contains("wrote") && out.contains("mcp.json"), "{out}");
    assert!(!sb.ext_path().exists());

    let doc: Value = serde_json::from_slice(&fs::read(&mcp).unwrap()).unwrap();
    assert_eq!(doc["$schema"], "https://pi.dev/schemas/mcp.schema.json");
    assert_eq!(doc["mcpServers"]["other"]["command"], "other-mcp");
    let mw = &doc["mcpServers"]["memorywhale"];
    assert!(Path::new(mw["command"].as_str().unwrap()).is_absolute());
    assert_eq!(mw["args"], json!([]));
    assert_eq!(mw["exposure"], "direct");
    assert!(mw["env"]["MEMORYWHALE_DATA_DIR"].is_string());

    let installed = fs::read(&mcp).unwrap();
    assert!(ok(sb.run(&[])).contains("unchanged"));
    assert_eq!(fs::read(&mcp).unwrap(), installed);
    assert!(ok(sb.run(&["--check"])).contains("ok"));
    bad(sb.run(&["--capture", "--check"]));

    let mut updated = doc.clone();
    updated["mcpServers"]["later"] = json!({"command": "later-mcp"});
    fs::write(&mcp, serde_json::to_vec_pretty(&updated).unwrap()).unwrap();

    assert!(ok(sb.run(&["--revert"])).contains("removed"));
    let after: Value = serde_json::from_slice(&fs::read(&mcp).unwrap()).unwrap();
    assert!(after["mcpServers"].get("memorywhale").is_none());
    assert_eq!(after["mcpServers"]["other"]["command"], "other-mcp");
    assert_eq!(after["mcpServers"]["later"]["command"], "later-mcp");
    assert!(!sb.mcp_owner().exists());
    assert!(ok(sb.run(&["--revert"])).contains("not installed"));
}

#[test]
fn pi_coding_agent_dir_override_and_empty_fallback() {
    let sb = Sandbox::new();
    let custom = sb.0.join("custom-pi-agent");

    assert!(ok(sb.run_in(&custom, &["--capture"])).contains("wrote"));
    assert!(custom.join("mcp.json").is_file());
    assert!(custom.join("extensions/memorywhale.ts").is_file());
    assert!(!sb.mcp_path().exists() && !sb.ext_path().exists());

    ok(sb.run_in(&custom, &["--capture", "--check"]));
    ok(sb.run_in(&custom, &["--revert"]));
    assert!(!custom.join("extensions/memorywhale.ts").exists());
    let after: Value = serde_json::from_slice(&fs::read(custom.join("mcp.json")).unwrap()).unwrap();
    assert!(after["mcpServers"].get("memorywhale").is_none());

    ok(sb
        .mw(&["integrate", "pi"])
        .env("PI_CODING_AGENT_DIR", "")
        .output()
        .unwrap());
    assert!(sb.mcp_path().is_file());
}

#[test]
fn capture_install_idempotent_reinstall_upgrade_and_revert() {
    let sb = Sandbox::new();

    assert!(ok(sb.run(&["--capture", "--dry-run"])).contains("would write"));
    assert!(!sb.pi_dir().exists());

    fs::create_dir_all(sb.pi_dir().join("extensions")).unwrap();
    let out = ok(sb.run(&["--capture"]));
    assert!(out.contains("mcp:") && out.contains("extension:"), "{out}");
    assert_eq!(
        fs::read_to_string(sb.ext_path()).unwrap(),
        expected_extension()
    );
    assert!(sb.ext_owner().is_file());
    assert!(!sb
        .pi_dir()
        .join("extensions/.memorywhale-pi-extension-owner.json")
        .exists());

    assert!(ok(sb.run(&["--capture"])).contains("unchanged"));
    ok(sb.run(&["--capture", "--check"]));

    // Owned unmodified older version is flagged by --check and upgraded on reinstall.
    let old_ext = "// older MemoryWhale extension\n";
    fs::write(sb.ext_path(), old_ext).unwrap();
    fs::write(
        sb.ext_owner(),
        serde_json::to_vec(&json!({"version": 1, "state": "active", "content": old_ext})).unwrap(),
    )
    .unwrap();
    assert!(bad(sb.run(&["--capture", "--check"])).contains("outdated"));
    assert!(ok(sb.run(&["--capture"])).contains("updated"));
    assert_eq!(
        fs::read_to_string(sb.ext_path()).unwrap(),
        expected_extension()
    );

    // --capture --revert removes only the extension while preserving MCP.
    assert!(ok(sb.run(&["--capture", "--revert"])).contains("removed"));
    assert!(!sb.ext_path().exists() && !sb.ext_owner().exists());
    ok(sb.run(&["--check"]));

    // Re-adding --capture keeps MCP and writes extension; full --revert removes both.
    let restored = ok(sb.run(&["--capture"]));
    assert!(
        restored.contains("unchanged") && restored.contains("wrote"),
        "{restored}"
    );
    assert!(ok(sb.run(&["--revert"])).contains("removed"));
    assert!(!sb.ext_path().exists() && !sb.ext_owner().exists() && !sb.mcp_owner().exists());
    assert!(sb.pi_dir().join("extensions").is_dir());
    let after: Value = serde_json::from_slice(&fs::read(sb.mcp_path()).unwrap()).unwrap();
    assert!(after["mcpServers"].get("memorywhale").is_none());
}

#[test]
fn refuses_to_overwrite_or_delete_user_modified_or_unowned_extension() {
    let sb = Sandbox::new();
    fs::create_dir_all(sb.pi_dir()).unwrap();
    fs::write(
        sb.mcp_path(),
        r#"{"mcpServers":{"other":{"command":"other-mcp"}}}"#,
    )
    .unwrap();

    ok(sb.run(&["--capture"]));
    let edited = format!("{}\n// user customization\n", expected_extension());
    fs::write(sb.ext_path(), &edited).unwrap();

    assert!(bad(sb.run(&["--capture"])).contains("modified"));
    assert_eq!(fs::read_to_string(sb.ext_path()).unwrap(), edited);
    bad(sb.run(&["--capture", "--dry-run"]));
    bad(sb.run(&["--capture", "--check"]));

    // Full --revert removes unmodified MCP entry (keeping other servers) and keeps modified file.
    let revert = ok(sb.run(&["--revert"]));
    assert!(
        revert.contains("removed memorywhale") && revert.contains("kept"),
        "{revert}"
    );
    assert_eq!(fs::read_to_string(sb.ext_path()).unwrap(), edited);
    let after: Value = serde_json::from_slice(&fs::read(sb.mcp_path()).unwrap()).unwrap();
    assert!(after["mcpServers"].get("memorywhale").is_none());
    assert_eq!(after["mcpServers"]["other"]["command"], "other-mcp");

    // Pre-existing unowned extension fails closed before touching mcp.json and survives --revert.
    let sb2 = Sandbox::new();
    fs::create_dir_all(sb2.ext_path().parent().unwrap()).unwrap();
    let custom = "// hand-written extension\n";
    fs::write(sb2.ext_path(), custom).unwrap();
    assert!(bad(sb2.run(&["--capture"])).contains("unowned"));
    assert!(!sb2.mcp_path().exists());
    assert!(ok(sb2.run(&["--capture", "--revert"])).contains("kept"));
    assert_eq!(fs::read_to_string(sb2.ext_path()).unwrap(), custom);
}

#[test]
fn custom_config_modified_mcp_and_invalid_cli_flags_fail_closed() {
    let sb = Sandbox::new();
    let custom = sb.0.join("project/.pi/mcp.json");
    let arg = custom.to_str().unwrap();

    ok(sb.run(&["--config", arg, "--dry-run"]));
    assert!(!custom.exists());
    ok(sb.run(&["--config", arg]));
    assert!(custom.is_file() && !sb.mcp_path().exists());
    ok(sb.run(&["--config", arg, "--check"]));

    let modified = fs::read_to_string(&custom)
        .unwrap()
        .replace("mw-mcp", "custom-mcp");
    fs::write(&custom, &modified).unwrap();
    for args in [
        &["--config", arg][..],
        &["--config", arg, "--check"][..],
        &["--config", arg, "--revert"][..],
    ] {
        bad(sb.run(args));
        assert_eq!(fs::read_to_string(&custom).unwrap(), modified);
    }

    for invalid in [
        &["--unknown"][..],
        &["--capture", "--capture"][..],
        &["--dry-run", "--revert"][..],
        &["--config"][..],
        &["--capture", "--config", arg, "--revert"][..],
        &["--skill", "SKILL.md"][..],
    ] {
        bad(sb.run(invalid));
    }
}

#[test]
fn doctor_and_onboard_report_pi_mcp_and_extension_status() {
    let sb = Sandbox::new();
    let pi_dir = sb.0.join("pi-agent");
    fs::create_dir_all(&pi_dir).unwrap();
    let run_mw = |args: &[&str]| {
        sb.mw(args)
            .env("PI_CODING_AGENT_DIR", &pi_dir)
            .output()
            .unwrap()
    };

    let before: Value = serde_json::from_str(&ok(run_mw(&["doctor", "--json"]))).unwrap();
    assert_eq!(before["integrations"]["pi"]["detected"], true);
    assert_eq!(before["integrations"]["pi"]["mcp"], "not_configured");
    assert_eq!(before["integrations"]["pi"]["hook"], "not_installed");

    let onboard: Value = serde_json::from_str(&ok(run_mw(&["onboard", "--json"]))).unwrap();
    let pi_entry = onboard["clients"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["client"] == "pi")
        .expect("pi listed in onboard");
    assert_eq!(pi_entry["suggested_command"], "mw integrate pi");

    ok(sb.run_in(&pi_dir, &["--capture"]));
    let after: Value = serde_json::from_str(&ok(run_mw(&["doctor", "--json"]))).unwrap();
    assert!(matches!(
        after["integrations"]["pi"]["mcp"].as_str(),
        Some("configured" | "reachable")
    ));
    assert_eq!(after["integrations"]["pi"]["hook"], "installed");
    let text = ok(run_mw(&["doctor"]));
    assert!(
        text.contains("  Pi\n") && text.contains("auto-capture hook   installed"),
        "{text}"
    );
}

#[cfg(unix)]
#[test]
fn rejects_symlink_extension_and_ancestor_without_touching_target() {
    use std::os::unix::fs::symlink;

    let sb = Sandbox::new();
    let target = sb.0.join("untouched.ts");
    fs::write(&target, "// private\n").unwrap();
    fs::create_dir_all(sb.ext_path().parent().unwrap()).unwrap();
    symlink(&target, sb.ext_path()).unwrap();
    bad(sb.run(&["--capture"]));
    assert_eq!(fs::read_to_string(&target).unwrap(), "// private\n");
    assert!(!sb.mcp_path().exists());

    fs::remove_file(sb.ext_path()).unwrap();
    fs::remove_dir(sb.ext_path().parent().unwrap()).unwrap();
    let linked_dir = sb.0.join("linked-ext-dir");
    fs::create_dir(&linked_dir).unwrap();
    symlink(&linked_dir, sb.ext_path().parent().unwrap()).unwrap();
    bad(sb.run(&["--capture"]));
    assert!(!linked_dir.join("memorywhale.ts").exists());
}

#[test]
fn interrupted_extension_revert_leaves_mcp_untouched() {
    let sb = Sandbox::new();
    ok(sb.run(&["--capture"]));
    let before = fs::read(sb.mcp_path()).unwrap();
    fs::write(sb.ext_owner(), "incomplete").unwrap();
    assert!(bad(sb.run(&["--revert"])).contains("recovery"));
    assert_eq!(fs::read(sb.mcp_path()).unwrap(), before);
    assert!(sb.mcp_owner().is_file() && sb.ext_path().is_file());
}
