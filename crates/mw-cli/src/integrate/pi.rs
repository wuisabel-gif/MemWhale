//! Pi coding agent integration: MCP server in `mcp.json` and optional capture
//! extension in `extensions/memorywhale.ts` (Interfaces layer).
//! Never executes `pi`. Reuses the MCP installer's guarded file transaction.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::capture_doctor;
use super::files::{command_on_path, read_existing};
use super::mcp_client::{
    self, absolute, atomic, atomic_tracked, guard_sources, read, safe, with_lock, McpAction,
    McpMode, McpOutcome, UniqueJson,
};
use super::report::{IntegrationReport, PieceStatus};

/// In-crate copy of `integrations/pi/extension/memorywhale.ts` so `cargo publish`
/// packages the asset inside `memorywhale-cli`.
pub(crate) const EXTENSION: &str = include_str!("../../integrate/pi/memorywhale.ts");

const USAGE: &str =
    "usage: mw integrate pi [--capture] [--config FILE] [--dry-run | --check | --revert]";
const EXT_RECOVERY: &str =
    "Pi extension setup was interrupted; manual recovery of extension and ownership journal is required";

#[derive(Debug, Clone, PartialEq, Eq)]
struct PiArgs {
    capture: bool,
    config: Option<PathBuf>,
    mode: McpMode,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExtensionOwner {
    version: u8,
    state: String,
    content: String,
}

enum ExtState {
    Absent,
    OwnedCurrent,
    OwnedOutdated,
    OwnedMissing,
    OwnedModified,
    Unowned,
}

struct ExtSnapshot {
    path: PathBuf,
    journal: PathBuf,
    lock: PathBuf,
    original: Option<Vec<u8>>,
    owned_bytes: Option<Vec<u8>>,
    owner: Option<ExtensionOwner>,
    desired: String,
    state: ExtState,
}

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n")
}

fn extension_source() -> String {
    normalize_newlines(EXTENSION)
}

fn owner_bytes(state: &str, content: &str) -> Result<Vec<u8>, String> {
    serde_json::to_vec(&ExtensionOwner {
        version: 1,
        state: state.to_string(),
        content: content.to_string(),
    })
    .map_err(|_| EXT_RECOVERY.to_string())
}

/// Pi's agent directory: `$PI_CODING_AGENT_DIR` when non-empty, else `$HOME/.pi/agent`.
fn agent_dir() -> Result<PathBuf, String> {
    let raw = std::env::var_os("PI_CODING_AGENT_DIR")
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .map(Ok)
        .unwrap_or_else(|| {
            crate::home_dir()
                .ok_or_else(|| "Cannot determine home directory".to_string())
                .map(|home| home.join(".pi/agent"))
        })?;
    absolute(raw)
}

fn parse_cli(args: &[String]) -> Result<PiArgs, String> {
    let (mut capture, mut config, mut mode) = (false, None, McpMode::Install);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--capture" if !capture => capture = true,
            "--config" if config.is_none() => {
                i += 1;
                let value = args
                    .get(i)
                    .filter(|s| !s.starts_with("--"))
                    .ok_or("--config requires a file")?;
                config = Some(PathBuf::from(value));
            }
            "--dry-run" if mode == McpMode::Install => mode = McpMode::DryRun,
            "--check" if mode == McpMode::Install => mode = McpMode::Check,
            "--revert" if mode == McpMode::Install => mode = McpMode::Revert,
            _ => return Err(USAGE.to_string()),
        }
        i += 1;
    }
    if capture && mode == McpMode::Revert && config.is_some() {
        return Err(
            "--config cannot be combined with --capture --revert; omit --capture to revert a custom MCP config"
                .to_string(),
        );
    }
    Ok(PiArgs {
        capture,
        config,
        mode,
    })
}

impl ExtSnapshot {
    fn load() -> Result<Self, String> {
        let dir = agent_dir()?;
        let path = dir.join("extensions/memorywhale.ts");
        let journal = dir.join(".memorywhale-pi-extension-owner.json");
        let lock = dir.join(".memorywhale-pi-extension.lock");
        safe(&lock)?;
        if fs::symlink_metadata(&lock).is_ok() {
            return Err(EXT_RECOVERY.to_string());
        }
        let original = read(&path)?;
        let owned_bytes = read(&journal)?;
        let owner: Option<ExtensionOwner> = owned_bytes
            .as_ref()
            .map(|bytes| {
                let value = serde_json::from_slice::<UniqueJson>(bytes)
                    .map_err(|_| EXT_RECOVERY.to_string())?
                    .0;
                serde_json::from_value(value).map_err(|_| EXT_RECOVERY.to_string())
            })
            .transpose()?;
        if owner
            .as_ref()
            .is_some_and(|o| o.version != 1 || o.state != "active")
        {
            return Err(EXT_RECOVERY.to_string());
        }
        let desired = extension_source();
        let state = match (&owner, &original) {
            (None, None) => ExtState::Absent,
            (None, Some(_)) => ExtState::Unowned,
            (Some(_), None) => ExtState::OwnedMissing,
            (Some(o), Some(bytes)) if bytes.as_slice() == o.content.as_bytes() => {
                if o.content == desired {
                    ExtState::OwnedCurrent
                } else {
                    ExtState::OwnedOutdated
                }
            }
            (Some(_), Some(_)) => ExtState::OwnedModified,
        };
        Ok(Self {
            path,
            journal,
            lock,
            original,
            owned_bytes,
            owner,
            desired,
            state,
        })
    }

    fn ensure_writable(&self) -> Result<(), String> {
        match self.state {
            ExtState::OwnedModified => Err(format!(
                "Pi capture extension at {} was modified; refusing to overwrite user changes",
                self.path.display()
            )),
            ExtState::Unowned => Err(format!(
                "An unowned Pi extension already exists at {}; refusing to overwrite it",
                self.path.display()
            )),
            _ => Ok(()),
        }
    }

    fn check(&self) -> Result<String, String> {
        let p = self.path.display();
        match self.state {
            ExtState::OwnedCurrent => Ok(format!("ok ({p}; live capture not tested)")),
            ExtState::Absent | ExtState::OwnedMissing => Err(format!(
                "Pi capture extension is not installed at {p}; run mw integrate pi --capture"
            )),
            ExtState::OwnedOutdated => Err(format!(
                "Pi capture extension at {p} is outdated; run mw integrate pi --capture to update it"
            )),
            ExtState::OwnedModified => {
                Err(format!("Pi capture extension at {p} was modified since install"))
            }
            ExtState::Unowned => Err(format!("Pi extension at {p} is not owned by MemoryWhale")),
        }
    }

    fn dry_run(&self) -> Result<String, String> {
        self.ensure_writable()?;
        let p = self.path.display();
        Ok(match self.state {
            ExtState::OwnedCurrent => format!("unchanged ({p})"),
            ExtState::OwnedOutdated => format!("would update {p}"),
            _ => format!("would write {p}"),
        })
    }

    fn install(&self) -> Result<String, String> {
        self.ensure_writable()?;
        let p = self.path.display();
        if matches!(self.state, ExtState::OwnedCurrent) {
            return Ok(format!("unchanged ({p})"));
        }
        let parent = self
            .path
            .parent()
            .ok_or_else(|| "Pi extension path has no parent".to_string())?;
        safe(parent)?;
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create {}: {err}", parent.display()))?;
        with_lock(&self.lock, |journal_started| {
            guard_sources(&self.path, &self.original, &self.journal, &self.owned_bytes)?;
            let pending = owner_bytes("pending", &self.desired)?;
            atomic_tracked(&self.journal, &self.owned_bytes, &pending, journal_started)?;
            atomic(&self.path, &self.original, self.desired.as_bytes())
                .map_err(|_| EXT_RECOVERY.to_string())?;
            let active = owner_bytes("active", &self.desired)?;
            atomic(&self.journal, &Some(pending), &active).map_err(|_| EXT_RECOVERY.to_string())
        })?;
        Ok(match self.state {
            ExtState::OwnedOutdated => format!("updated {p}"),
            _ => format!("wrote {p}"),
        })
    }

    /// Returns `Ok(None)` when no extension was installed; otherwise a human
    /// summary of whether it was removed or kept untouched.
    fn revert(&self) -> Result<Option<String>, String> {
        let p = self.path.display();
        match self.state {
            ExtState::Absent => Ok(None),
            ExtState::OwnedModified => Ok(Some(format!(
                "kept {p} (modified since install; not removed)"
            ))),
            ExtState::Unowned => Ok(Some(format!(
                "kept {p} (not installed by MemoryWhale; not removed)"
            ))),
            ExtState::OwnedMissing => {
                with_lock(&self.lock, |journal_started| {
                    guard_sources(&self.path, &self.original, &self.journal, &self.owned_bytes)?;
                    *journal_started = true;
                    fs::remove_file(&self.journal).map_err(|_| EXT_RECOVERY.to_string())
                })?;
                Ok(None)
            }
            ExtState::OwnedCurrent | ExtState::OwnedOutdated => {
                let owner = self
                    .owner
                    .as_ref()
                    .ok_or_else(|| EXT_RECOVERY.to_string())?;
                with_lock(&self.lock, |journal_started| {
                    guard_sources(&self.path, &self.original, &self.journal, &self.owned_bytes)?;
                    let pending = owner_bytes("pending", &owner.content)?;
                    atomic_tracked(&self.journal, &self.owned_bytes, &pending, journal_started)?;
                    fs::remove_file(&self.path).map_err(|_| EXT_RECOVERY.to_string())?;
                    fs::remove_file(&self.journal).map_err(|_| EXT_RECOVERY.to_string())
                })?;
                Ok(Some(format!("removed {p}")))
            }
        }
    }
}

fn describe_mcp(outcome: &McpOutcome) -> String {
    let p = outcome.path.display();
    match outcome.action {
        McpAction::Installed => format!("wrote {p}"),
        McpAction::Updated => format!("updated executable path in {p}"),
        McpAction::Unchanged => format!("unchanged ({p})"),
        McpAction::Removed => format!("removed memorywhale from {p}"),
        McpAction::NothingToRemove => format!("not installed ({p})"),
        McpAction::WouldInstall => format!("would write {p}"),
        McpAction::WouldUpdate => format!("would update executable path in {p}"),
        McpAction::Checked => format!("ok ({p}; connectivity not tested)"),
    }
}

fn print_summary(header: &str, mcp: Option<&McpOutcome>, ext: Option<&str>, footer: Option<&str>) {
    println!("{header}");
    if let Some(mcp) = mcp {
        println!("  mcp:       {}", describe_mcp(mcp));
    }
    if let Some(ext) = ext {
        println!("  extension: {ext}");
    }
    if let Some(footer) = footer {
        println!("{footer}");
    }
}

/// `mw integrate pi [--capture] [--config FILE] [--dry-run | --check | --revert]`
pub fn cli(args: &[String]) -> Result<(), String> {
    let parsed = parse_cli(args)?;
    match parsed.mode {
        McpMode::Install => {
            let ext_snap = if parsed.capture {
                // Validate extension before touching mcp.json so a user-file conflict
                // fails cleanly without partially writing MCP configuration.
                let snap = ExtSnapshot::load()?;
                snap.ensure_writable()?;
                Some(snap)
            } else {
                None
            };
            let mcp = mcp_client::run_client("pi", parsed.config, McpMode::Install)?;
            let ext = ext_snap
                .as_ref()
                .map(ExtSnapshot::install)
                .transpose()
                .map_err(|err| {
                    format!(
                        "MCP: {}. Pi extension install failed: {err}",
                        describe_mcp(&mcp)
                    )
                })?;
            let header = if ext.is_some() {
                "MemoryWhale installed for Pi."
            } else {
                "MemoryWhale MCP configured for Pi."
            };
            print_summary(
                header,
                Some(&mcp),
                ext.as_deref(),
                Some("Restart Pi or run /reload to pick up the changes."),
            );
        }
        McpMode::DryRun => {
            let ext = parsed
                .capture
                .then(|| ExtSnapshot::load()?.dry_run())
                .transpose()?;
            let mcp = mcp_client::run_client("pi", parsed.config, McpMode::DryRun)?;
            print_summary(
                "Dry run for Pi integration (no files written):",
                Some(&mcp),
                ext.as_deref(),
                None,
            );
        }
        McpMode::Check => {
            let mcp = mcp_client::run_client("pi", parsed.config, McpMode::Check)?;
            let ext = parsed
                .capture
                .then(|| ExtSnapshot::load()?.check())
                .transpose()?;
            print_summary(
                "MemoryWhale integration check for Pi:",
                Some(&mcp),
                ext.as_deref(),
                None,
            );
        }
        McpMode::Revert if parsed.capture => {
            let snap = ExtSnapshot::load()?;
            let ext = snap
                .revert()?
                .unwrap_or_else(|| format!("not installed ({})", snap.path.display()));
            print_summary(
                "MemoryWhale capture extension reverted for Pi (MCP unchanged).",
                None,
                Some(&ext),
                None,
            );
        }
        McpMode::Revert => {
            let snapshot = parsed
                .config
                .is_none()
                .then(ExtSnapshot::load)
                .transpose()?;
            let mcp = mcp_client::run_client("pi", parsed.config, McpMode::Revert)?;
            let ext = snapshot
                .as_ref()
                .map(ExtSnapshot::revert)
                .transpose()
                .map_err(|err| {
                    format!(
                        "MCP: {}. Pi extension revert failed: {err}",
                        describe_mcp(&mcp)
                    )
                })?
                .flatten();
            print_summary(
                "MemoryWhale reverted for Pi.",
                Some(&mcp),
                ext.as_deref(),
                None,
            );
        }
    }
    Ok(())
}

/// Read-only `mw doctor` and `mw onboard` status for Pi.
pub(crate) fn doctor_report(mcp_stdio_ok: bool) -> IntegrationReport {
    let env_set = std::env::var_os("PI_CODING_AGENT_DIR").is_some_and(|v| !v.is_empty());
    let Ok(config_dir) = agent_dir() else {
        return IntegrationReport::not_detected("Pi", "pi");
    };
    if !(env_set || config_dir.exists() || command_on_path("pi")) {
        return IntegrationReport::not_detected("Pi", "pi");
    }
    IntegrationReport::capture_client(
        "Pi",
        "pi",
        "pi --capture",
        capture_doctor::mcp_status(mcp_client::installed_command("pi"), mcp_stdio_ok),
        inspect_extension_status(&config_dir),
    )
}

fn inspect_extension_status(config_dir: &Path) -> PieceStatus {
    match read_existing(&config_dir.join("extensions/memorywhale.ts")) {
        Ok(None) => PieceStatus::NotInstalled,
        Err(_) => PieceStatus::Unreadable,
        Ok(Some(text)) if normalize_newlines(&text) == extension_source() => PieceStatus::Installed,
        Ok(Some(_)) => PieceStatus::Stale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_extension_matches_integrations_source() {
        let shipped = include_str!("../../../../integrations/pi/extension/memorywhale.ts");
        assert_eq!(normalize_newlines(EXTENSION), normalize_newlines(shipped));
    }

    #[test]
    fn parse_cli_validates_flag_combinations() {
        let s = |items: &[&str]| items.iter().map(|v| (*v).to_string()).collect::<Vec<_>>();
        assert_eq!(
            parse_cli(&s(&[])).unwrap(),
            PiArgs {
                capture: false,
                config: None,
                mode: McpMode::Install
            }
        );
        assert_eq!(
            parse_cli(&s(&["--capture", "--dry-run"])).unwrap(),
            PiArgs {
                capture: true,
                config: None,
                mode: McpMode::DryRun
            }
        );
        assert_eq!(
            parse_cli(&s(&["--revert", "--capture"])).unwrap(),
            PiArgs {
                capture: true,
                config: None,
                mode: McpMode::Revert
            }
        );
        assert_eq!(
            parse_cli(&s(&["--config", "custom.json", "--check"])).unwrap(),
            PiArgs {
                capture: false,
                config: Some(PathBuf::from("custom.json")),
                mode: McpMode::Check
            }
        );
        for invalid in [
            &["--unknown"][..],
            &["--capture", "--capture"][..],
            &["--config"][..],
            &["--config", "--revert"][..],
            &["--config", "a.json", "--config", "b.json"][..],
            &["--dry-run", "--revert"][..],
            &["--check", "--revert"][..],
            &["--skill", "SKILL.md"][..],
            &["--capture", "--config", "custom.json", "--revert"][..],
        ] {
            assert!(
                parse_cli(&s(invalid)).is_err(),
                "expected error for {invalid:?}"
            );
        }
    }

    #[test]
    fn inspect_extension_status_covers_all_states() {
        let dir = std::env::temp_dir().join(format!("mw-pi-ext-status-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("extensions")).unwrap();
        let ext = dir.join("extensions/memorywhale.ts");
        assert_eq!(inspect_extension_status(&dir), PieceStatus::NotInstalled);
        fs::write(&ext, extension_source()).unwrap();
        assert_eq!(inspect_extension_status(&dir), PieceStatus::Installed);
        fs::write(&ext, "// edited by user\n").unwrap();
        assert_eq!(inspect_extension_status(&dir), PieceStatus::Stale);
        fs::write(&ext, [0xff, 0xfe]).unwrap();
        assert_eq!(inspect_extension_status(&dir), PieceStatus::Unreadable);
        let _ = fs::remove_dir_all(&dir);
    }
}
