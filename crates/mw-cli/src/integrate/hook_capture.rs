//! Capture-only hook configuration adapter for Cursor, Codex, and Gemini CLI
//! (Interfaces).
//! On Linux and macOS each client runs a hook's `command` with `sh -c`; on
//! Windows all three run it with PowerShell (`-Command`), so the command is
//! written in PowerShell syntax there.
//! Never executes a client. Reuses the MCP installer's generic guarded file
//! transaction, not MCP setup.
use super::mcp_client::{
    absolute, atomic, atomic_tracked, guard_sources, read, safe, sidecar, usable_executable,
    with_lock, UniqueJson, LIMIT,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, path::PathBuf};

/// What differs between the clients whose hooks file this adapter edits.
struct Client {
    name: &'static str,
    /// The `mw integrate` / `--from-hook` name.
    flag: &'static str,
    /// Hooks file under `$HOME`.
    default_file: &'static str,
    events: &'static [&'static str],
    /// Events that get the pre-run warning hook (`--before-hook`) instead of
    /// capture (`--from-hook`).
    before_events: &'static [&'static str],
    /// The `version` the file must declare, if the client uses one.
    version: Option<u64>,
    empty: &'static [u8],
    entry: fn(String) -> Value,
}

// https://cursor.com/docs/agent/hooks
const CURSOR: Client = Client {
    name: "Cursor",
    flag: "cursor",
    default_file: ".cursor/hooks.json",
    events: &["postToolUse", "postToolUseFailure"],
    before_events: &[],
    version: Some(1),
    empty: b"{\"version\":1,\"hooks\":{}}",
    entry: |command| json!({"type":"command", "command":command, "matcher":"Shell", "timeout":5}),
};

// https://developers.openai.com/codex/hooks: entries are matcher groups.
const CODEX: Client = Client {
    name: "Codex",
    flag: "codex",
    default_file: ".codex/hooks.json",
    events: &["PostToolUse"],
    before_events: &["PreToolUse"],
    version: None,
    empty: b"{\"hooks\":{}}",
    entry: |command| json!({"matcher":"Bash", "hooks":[{"type":"command", "command":command, "timeout":5}]}),
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Owner {
    version: u8,
    state: String,
    entries: Value,
}

/// `text` as one single-quoted word for the shell that runs hooks.
#[cfg(not(windows))]
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\"'\"'"))
}

/// PowerShell treats the curly single quotes like `'`; doubling any of them
/// keeps it literal inside a single-quoted string.
#[cfg(windows)]
fn is_ps_quote(c: char) -> bool {
    matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}')
}

/// `text` as one single-quoted word for the shell that runs hooks.
#[cfg(windows)]
fn quote(text: &str) -> String {
    let mut out = String::from("'");
    for c in text.chars() {
        if is_ps_quote(c) {
            out.push(c);
        }
        out.push(c);
    }
    out.push('\'');
    out
}

fn desired(client: &Client) -> Result<Value, String> {
    let exe = super::files::stable_executable("mw-remember")
        .ok()
        .filter(|path| usable_executable(path))
        .ok_or("Cannot locate executable mw-remember beside mw or on PATH")?;
    let mut command = String::new();
    if let Some(dir) = std::env::var_os("MEMORYWHALE_DATA_DIR") {
        let dir = PathBuf::from(dir);
        let dir = if dir.is_absolute() {
            dir
        } else {
            std::env::current_dir()
                .map_err(|_| invalid(client))?
                .join(dir)
        };
        let dir = quote(dir.to_str().ok_or("Data directory is not UTF-8")?);
        if cfg!(windows) {
            command.push_str(&format!("$env:MEMORYWHALE_DATA_DIR={dir}; "));
        } else {
            command.push_str(&format!("MEMORYWHALE_DATA_DIR={dir} "));
        }
    }
    // PowerShell prints a quoted path instead of running it without `&`.
    if cfg!(windows) {
        command.push_str("& ");
    }
    command.push_str(&quote(exe.to_str().ok_or("mw-remember path is not UTF-8")?));
    let capture = (client.entry)(format!("{command} --from-hook {}", client.flag));
    let before = (client.entry)(format!("{command} --before-hook {}", client.flag));
    Ok(Value::Object(
        client
            .events
            .iter()
            .map(|event| (event.to_string(), capture.clone()))
            .chain(
                client
                    .before_events
                    .iter()
                    .map(|event| (event.to_string(), before.clone())),
            )
            .collect(),
    ))
}

impl Client {
    /// Every hooks-file event this client owns, capture and pre-run.
    fn all_events(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.events.iter().chain(self.before_events).copied()
    }
}

/// `entries` with each hook command's quoted executable path blanked, so two
/// installs can be compared apart from where `mw-remember` lives.
fn without_executable(entries: &Value) -> Value {
    static EXE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    // A doubled apostrophe belongs to the PowerShell path, not the prefix.
    let exe =
        EXE.get_or_init(|| regex::Regex::new(r"'(?:[^']|'')*' --(from|before)-hook ").unwrap());
    match entries {
        Value::String(s) => Value::String(exe.replace(s, "'' --$1-hook ").into_owned()),
        Value::Array(items) => Value::Array(items.iter().map(without_executable).collect()),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), without_executable(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn invalid(client: &Client) -> String {
    format!(
        "Invalid {} hooks configuration (contents withheld)",
        client.name
    )
}

fn recovery(client: &Client) -> String {
    format!("{} capture ownership is interrupted or modified; manual recovery required (contents withheld)", client.name)
}

fn stale(client: &Client) -> String {
    format!("{} capture executable or data-directory settings changed; explicitly --revert with the same --hooks-file selection, then reinstall", client.name)
}

fn parse(client: &Client, bytes: Option<&[u8]>) -> Result<Value, String> {
    let mut doc = serde_json::from_slice::<UniqueJson>(bytes.unwrap_or(client.empty))
        .map_err(|_| invalid(client))?
        .0;
    if !doc.is_object()
        || client
            .version
            .is_some_and(|v| doc.get("version").and_then(Value::as_u64) != Some(v))
    {
        return Err(match client.version {
            Some(v) => format!(
                "{} hooks requires version {v} and an unambiguous JSON object",
                client.name
            ),
            None => format!("{} hooks requires an unambiguous JSON object", client.name),
        });
    }
    if doc.get("hooks").is_none() {
        doc["hooks"] = json!({});
    }
    let hooks = doc["hooks"].as_object().ok_or_else(|| invalid(client))?;
    for entries in hooks.values() {
        let entries = entries.as_array().ok_or_else(|| invalid(client))?;
        let bad = |e: &Value| !e.is_object() || e.get("command").is_some_and(|c| !c.is_string());
        if entries.iter().any(|e| {
            bad(e)
                || e.get("hooks").is_some_and(|nested| {
                    nested
                        .as_array()
                        .is_none_or(|nested| nested.iter().any(bad))
                })
        }) {
            return Err(invalid(client));
        }
    }
    Ok(doc)
}

/// A hook entry (or a Codex matcher group holding one) that runs MemoryWhale.
fn ours(entry: &Value) -> bool {
    let runs_mw = |e: &Value| {
        e.get("command").and_then(Value::as_str).is_some_and(|s| {
            let s = s.to_ascii_lowercase();
            s.contains("mw-remember") || s.contains("--from-hook") || s.contains("--before-hook")
        })
    };
    runs_mw(entry)
        || entry
            .get("hooks")
            .and_then(Value::as_array)
            .is_some_and(|nested| nested.iter().any(runs_mw))
}

/// MemoryWhale hook commands in `flag`'s (codex/cursor) default hooks file.
pub(super) fn installed_commands(flag: &str) -> Result<Vec<String>, String> {
    let client = match flag {
        "codex" => &CODEX,
        "gemini" => &GEMINI,
        _ => &CURSOR,
    };
    let path = std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
        .ok_or("Cannot determine home directory")?
        .join(client.default_file);
    let doc = parse(client, read(&path)?.as_deref())?;
    let mut commands = Vec::new();
    for entries in doc["hooks"]
        .as_object()
        .into_iter()
        .flat_map(|h| h.values())
    {
        for entry in entries.as_array().into_iter().flatten().filter(|e| ours(e)) {
            let nested = entry["hooks"].as_array().into_iter().flatten();
            for hook in std::iter::once(entry).chain(nested) {
                if let Some(command) = hook["command"].as_str() {
                    commands.push(command.to_string());
                }
            }
        }
    }
    Ok(commands)
}

/// Every `mw-remember` path named by hook commands inside `entries`.
fn hook_executables(entries: &Value) -> Vec<String> {
    match entries {
        Value::String(s) => hook_executable(s).into_iter().collect(),
        Value::Array(items) => items.iter().flat_map(hook_executables).collect(),
        Value::Object(map) => map.values().flat_map(hook_executables).collect(),
        _ => Vec::new(),
    }
}

/// The quoted `mw-remember` path in a hook command this adapter wrote.
pub(super) fn hook_executable(command: &str) -> Option<String> {
    let end = command
        .find("' --from-hook ")
        .or_else(|| command.find("' --before-hook "))?;
    unquote_tail(&command[..end])
}

#[cfg(not(windows))]
fn unquote_tail(quoted: &str) -> Option<String> {
    let quote = quoted.rfind('\'')?;
    Some(quoted[quote + 1..].to_string())
}

/// The PowerShell single-quoted word that `quoted` ends with, minus its
/// opening quote: walk back past doubled quotes to the one that opens it.
#[cfg(windows)]
fn unquote_tail(quoted: &str) -> Option<String> {
    let chars: Vec<char> = quoted.chars().collect();
    let mut i = chars.len();
    while i > 0 {
        i -= 1;
        if !is_ps_quote(chars[i]) {
            continue;
        }
        if i > 0 && is_ps_quote(chars[i - 1]) {
            i -= 1;
            continue;
        }
        let mut out = String::new();
        let mut rest = chars[i + 1..].iter().peekable();
        while let Some(&c) = rest.next() {
            out.push(c);
            if is_ps_quote(c) {
                rest.next();
            }
        }
        return Some(out);
    }
    None
}

// https://geminicli.com/docs/hooks/: matcher groups like Codex; `matcher` is a
// regex over tool names, `timeout` is in milliseconds, and the hooks share
// settings.json with everything else, which `parse` keeps.
const GEMINI: Client = Client {
    name: "Gemini CLI",
    flag: "gemini",
    default_file: ".gemini/settings.json",
    events: &["AfterTool"],
    before_events: &[],
    version: None,
    empty: b"{\"hooks\":{}}",
    entry: |command| json!({"matcher":"^run_shell_command$", "hooks":[{"name":"memorywhale", "type":"command", "command":command, "timeout":5000}]}),
};

pub fn gemini_cli(args: &[String]) -> Result<(), String> {
    run(&GEMINI, args).map_err(|e| e.replace("MCP", "Gemini CLI capture"))
}

pub fn cli(args: &[String]) -> Result<(), String> {
    run(&CURSOR, args).map_err(|e| e.replace("MCP", "Cursor capture"))
}

pub fn codex_cli(args: &[String]) -> Result<(), String> {
    run(&CODEX, args).map_err(|e| e.replace("MCP", "Codex capture"))
}

fn run(client: &Client, args: &[String]) -> Result<(), String> {
    let name = client.name;
    if !cfg!(any(target_os = "linux", target_os = "macos", windows)) {
        return Err(format!(
            "{name} capture installation supports local Linux, macOS, Windows and WSL only"
        ));
    }
    let mut config = None;
    let mut mode = "install";
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--hooks-file" if config.is_none() => {
                i += 1;
                config = Some(PathBuf::from(args.get(i).filter(|s| !s.starts_with("--"))
                    .ok_or("--hooks-file requires a path")?));
            }
            "--dry-run" | "--check" | "--revert" if mode == "install" => mode = &args[i],
            _ => return Err(format!("Usage: mw integrate {} --capture [--hooks-file PATH] [--dry-run | --check | --revert]", client.flag)),
        }
        i += 1;
    }
    let custom = config.is_some();
    let path = absolute(match config {
        Some(p) => p,
        None => std::env::var_os("HOME")
            .map(PathBuf::from)
            .or_else(dirs::home_dir)
            .ok_or("Cannot determine home directory")?
            .join(client.default_file),
    })?;
    let journal = sidecar(
        &path,
        &format!(".memorywhale-{}-capture-owner.json", client.flag),
    );
    let lock = sidecar(&path, &format!(".memorywhale-{}-capture.lock", client.flag));
    safe(&lock)?;
    if fs::symlink_metadata(&lock).is_ok() {
        return Err(recovery(client));
    }
    let original = read(&path)?;
    let owned_bytes = read(&journal)?;
    let mut doc = parse(client, original.as_deref())?;
    let owner: Option<Owner> = owned_bytes
        .as_ref()
        .map(|b| {
            let value = serde_json::from_slice::<UniqueJson>(b)
                .map_err(|_| recovery(client))?
                .0;
            serde_json::from_value(value).map_err(|_| recovery(client))
        })
        .transpose()?;
    if let Some(o) = &owner {
        if o.version != 1
            || o.state != "active"
            || o.entries.as_object().map(|v| v.len()) != Some(client.all_events().count())
            || client
                .all_events()
                .any(|e| !o.entries[e].is_object() || !ours(&o.entries[e]))
        {
            return Err(recovery(client));
        }
        for event in client.all_events() {
            let count = doc["hooks"][event]
                .as_array()
                .map(|a| a.iter().filter(|v| **v == o.entries[event]).count());
            if count != Some(1) {
                return Err(recovery(client));
            }
        }
    }
    for (event, entries) in doc["hooks"].as_object().ok_or_else(|| invalid(client))? {
        for entry in entries.as_array().ok_or_else(|| invalid(client))? {
            if ours(entry)
                && !owner.as_ref().is_some_and(|o| {
                    client.all_events().any(|e| e == event.as_str()) && o.entries[event] == *entry
                })
            {
                return Err("Unowned MemoryWhale hook conflict; no configuration changed".into());
            }
        }
    }
    if mode == "--revert" && owner.is_none() {
        println!("No owned {name} capture hooks to remove.");
        return Ok(());
    }
    if mode == "--check" && owner.is_none() {
        return Err(format!("{name} capture hooks are not installed"));
    }
    let mut previous = None;
    let entries = if mode == "--revert" {
        owner
            .as_ref()
            .ok_or_else(|| recovery(client))?
            .entries
            .clone()
    } else {
        let entries =
            desired(client).map_err(|e| if owner.is_some() { stale(client) } else { e })?;
        if let Some(o) = &owner {
            if o.entries == entries {
                println!("{name} capture local configuration and executable paths match; live capture not tested. No files changed.");
                return Ok(());
            }
            // Only where mw-remember lives changed (e.g. a versioned Homebrew
            // path from an older install): update in place.
            let replaceable = |v: &Value| {
                v.to_string().contains("--from-hook")
                    && hook_executables(v).iter().all(|old| {
                        super::files::replaceable_executable(
                            std::path::Path::new(old),
                            hook_executables(&entries).first().map(PathBuf::from),
                        )
                    })
            };
            if without_executable(&o.entries) != without_executable(&entries)
                || !replaceable(&o.entries)
            {
                return Err(stale(client));
            }
            if mode == "--check" {
                return Err(format!("{name} capture hooks point at an old mw-remember path; run mw integrate {} --capture to update them", client.flag));
            }
            previous = Some(o.entries.clone());
        }
        entries
    };
    for event in client.all_events() {
        if mode == "--revert" {
            doc["hooks"][event]
                .as_array_mut()
                .ok_or_else(|| recovery(client))?
                .retain(|e| *e != entries[event]);
            // An event list we emptied was ours alone; leave no empty key.
            if doc["hooks"][event].as_array().is_some_and(Vec::is_empty) {
                if let Some(hooks) = doc["hooks"].as_object_mut() {
                    hooks.remove(event);
                }
            }
        } else {
            if let Some(previous) = &previous {
                doc["hooks"][event]
                    .as_array_mut()
                    .ok_or_else(|| recovery(client))?
                    .retain(|e| *e != previous[event]);
            }
            if doc["hooks"].get(event).is_none() {
                doc["hooks"][event] = json!([]);
            }
            doc["hooks"][event]
                .as_array_mut()
                .ok_or_else(|| invalid(client))?
                .push(entries[event].clone());
        }
    }
    let output = serde_json::to_vec_pretty(&doc).map_err(|_| invalid(client))?;
    if output.len() as u64 > LIMIT {
        return Err(format!("{name} hooks exceeds supported size limit"));
    }
    if mode == "--dry-run" {
        println!("Would {} {name} shell-command capture hooks ({}); no files written, live capture not tested.", if previous.is_some() { "update the mw-remember path in" } else { "install" }, client.all_events().collect::<Vec<_>>().join(", "));
    } else {
        let parent = path.parent().ok_or_else(|| invalid(client))?;
        safe(parent)?;
        fs::create_dir_all(parent).map_err(|_| invalid(client))?;
        with_lock(&lock, |started| {
            guard_sources(&path, &original, &journal, &owned_bytes)?;
            let mut next = Owner {
                version: 1,
                state: "pending".into(),
                entries,
            };
            let pending = serde_json::to_vec(&next).map_err(|_| invalid(client))?;
            atomic_tracked(&journal, &owned_bytes, &pending, started)?;
            atomic(&path, &original, &output)?;
            if mode == "--revert" {
                if read(&journal)? != Some(pending) {
                    return Err(recovery(client));
                }
                fs::remove_file(&journal).map_err(|_| recovery(client))?;
            } else {
                next.state = "active".into();
                atomic(
                    &journal,
                    &Some(pending),
                    &serde_json::to_vec(&next).map_err(|_| invalid(client))?,
                )?;
            }
            Ok(())
        })?;
        println!("{name} capture hooks {}. Live capture not tested; normal {name} hook trust still applies.", if mode == "--revert" { "removed" } else if previous.is_some() { "updated to the current mw-remember path" } else { "installed" });
    }
    if custom {
        println!("Custom hooks file only; not automatically registered with {name}.");
    }
    Ok(())
}

#[test]
fn path_refresh_preserves_powershell_data_directory() {
    let entry = |data: &str, exe: &str| {
        Value::String(format!(
            "$env:MEMORYWHALE_DATA_DIR='{data}'; & '{exe}' --from-hook codex"
        ))
    };
    let old = entry("Ada''s data", r"C:\Ada''s tools\mw-remember.exe");
    let new = entry("Ada''s data", r"C:\new\mw-remember.exe");
    assert_eq!(without_executable(&old), without_executable(&new));
    assert_ne!(
        without_executable(&old),
        without_executable(&entry("other", r"C:\new\mw-remember.exe"))
    );
}
