//! Parse explicitly selected client hook JSON into a [`CommandRecord`].
//!
//! The installer names the client on the argv (`--from-hook claude` /
//! `--from-hook rho` / `--from-hook cursor` / `--from-hook codewhale` /
//! `--from-hook codex` / `--from-hook gemini` / `--from-hook pi` /
//! `--from-hook kiro`).
//! This module does not guess the client from JSON.

use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

use crate::remember::CommandRecord;

pub mod codewhale;
mod cursor;
pub const MAX_CURSOR_HOOK_BYTES: u64 = 4 * 1024 * 1024;

pub fn cursor_record_from_slice(bytes: &[u8]) -> Result<Option<CommandRecord>, &'static str> {
    if bytes.len() as u64 > MAX_CURSOR_HOOK_BYTES {
        return Err("Cursor hook payload exceeds 4 MiB; event skipped");
    }
    let value: Value =
        serde_json::from_slice(bytes).map_err(|_| "invalid Cursor hook JSON; event skipped")?;
    cursor::parse(&value)
}

const MAX_OUTPUT: usize = 20_000;
const RHO_NO_COMMAND: &str = "[rho:after_tool_use]";
const RHO_TRUNCATION_NOTE: &str = "[rho: upstream truncation; affected fields omitted]";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Rho,
    Cursor,
    Codewhale,
    Codex,
    Gemini,
    Pi,
    Kiro,
}

impl Agent {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "claude" | "claude-code" => Some(Self::Claude),
            "rho" => Some(Self::Rho),
            "cursor" => Some(Self::Cursor),
            "codewhale" => Some(Self::Codewhale),
            "codex" => Some(Self::Codex),
            "gemini" | "gemini-cli" => Some(Self::Gemini),
            "pi" => Some(Self::Pi),
            "kiro" | "kiro-cli" => Some(Self::Kiro),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => memorywhale_core::provenance::AGENT_CLAUDE,
            Self::Rho => memorywhale_core::provenance::AGENT_RHO,
            Self::Cursor => memorywhale_core::provenance::AGENT_CURSOR,
            Self::Codewhale => memorywhale_core::provenance::AGENT_CODEWHALE,
            Self::Codex => memorywhale_core::provenance::AGENT_CODEX,
            Self::Gemini => memorywhale_core::provenance::AGENT_GEMINI,
            Self::Pi => memorywhale_core::provenance::AGENT_PI,
            Self::Kiro => memorywhale_core::provenance::AGENT_KIRO,
        }
    }
}

/// The command and working directory from a pre-run hook payload (Claude Code
/// `PreToolUse`, Codex `PreToolUse`, Kiro `PreToolUse` for `execute_bash` or
/// `execute_pwsh`, or a Pi `tool_call` event with the
/// session's `cwd` added) for a shell tool (Pi's `bash` or `powershell`);
/// `None` for other tools or an empty command.
pub fn before_command(bytes: &[u8]) -> Option<(String, Option<String>)> {
    let payload: Value = serde_json::from_slice(bytes).ok()?;
    let input = if is_claude_shell_tool(payload.get("tool_name"))
        || is_kiro_shell_tool(payload.get("tool_name"))
    {
        payload.get("tool_input")
    } else if is_pi_shell_tool(payload.get("toolName")) {
        payload.get("input")
    } else {
        return None;
    };
    let command = input
        .and_then(|input| input.get("command"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|command| !command.is_empty())?
        .to_string();
    let cwd = nonempty_str(payload.get("cwd")).map(str::to_string);
    Some((command, cwd))
}

pub fn record_from_slice(bytes: &[u8], agent: Agent) -> Option<CommandRecord> {
    if agent == Agent::Codewhale {
        return codewhale::record_from_slice(bytes).ok().flatten();
    }
    if agent == Agent::Cursor {
        return cursor_record_from_slice(bytes).ok().flatten();
    }
    let value: Value = serde_json::from_slice(bytes).ok()?;
    record_from_value(&value, agent)
}

pub fn record_from_value(payload: &Value, agent: Agent) -> Option<CommandRecord> {
    match agent {
        Agent::Claude => payload.as_object().and_then(claude),
        Agent::Rho => rho(payload),
        Agent::Cursor => cursor::parse(payload).ok().flatten(),
        Agent::Codewhale => codewhale::record_from_value(payload),
        Agent::Codex => payload.as_object().and_then(codex),
        Agent::Gemini => payload.as_object().and_then(gemini),
        Agent::Pi => payload.as_object().and_then(pi),
        Agent::Kiro => payload.as_object().and_then(kiro),
    }
}

/// Claude Code's `Bash` tool, or its `PowerShell` tool on Windows, whose
/// input and result fields match `Bash`. Codex names its shell tool `Bash` too.
fn is_claude_shell_tool(tool_name: Option<&Value>) -> bool {
    matches!(
        tool_name.and_then(Value::as_str),
        Some("Bash" | "PowerShell")
    )
}

fn claude(payload: &serde_json::Map<String, Value>) -> Option<CommandRecord> {
    if !is_claude_shell_tool(payload.get("tool_name")) {
        return None;
    }
    let tool_input = as_object(payload.get("tool_input"));
    let command = tool_input
        .and_then(|input| input.get("command"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if command.is_empty() {
        return None;
    }

    let cwd = nonempty_str(payload.get("cwd"))
        .map(str::to_string)
        .or_else(|| {
            tool_input.and_then(|input| nonempty_str(input.get("cwd")).map(str::to_string))
        });
    let event = payload
        .get("hook_event_name")
        .and_then(Value::as_str)
        .unwrap_or("");

    let (stdout, stderr, exit_code) = if event == "PostToolUseFailure" {
        let stderr = truncate(
            payload
                .get("error")
                .map(value_as_string)
                .unwrap_or_default(),
        );
        let exit_code = bash_exit_code(payload, None);
        (String::new(), stderr, exit_code)
    } else {
        let tool_response = as_object(payload.get("tool_response"));
        let stdout = truncate(first_str(tool_response, &["stdout", "output"]));
        let stderr = truncate(first_str(tool_response, &["stderr"]));
        let is_error = tool_response.is_some_and(|response| {
            boolish(response.get("is_error"))
                || boolish(response.get("isError"))
                || boolish(response.get("interrupted"))
        });
        let exit_code =
            bash_exit_code(payload, tool_response).or(Some(if is_error { 1 } else { 0 }));
        (stdout, stderr, exit_code)
    };

    Some(CommandRecord {
        cwd,
        exit_code,
        stdout,
        stderr,
        notes: "agent:claude-code".to_string(),
        command_parts: vec![command],
        capture_kind: "full".to_string(),
        agent: Some(Agent::Claude.as_str().to_string()),
    })
}

/// Codex `PostToolUse` for its `Bash` tool. Codex's docs describe
/// `tool_response` as `{exit_code, stdout, stderr}`, but current Codex sends the
/// command's combined output as one string with no exit code, so both shapes
/// are accepted and the exit stays unknown for the string form.
fn codex(payload: &serde_json::Map<String, Value>) -> Option<CommandRecord> {
    if payload.get("tool_name").and_then(Value::as_str) != Some("Bash") {
        return None;
    }
    let command = as_object(payload.get("tool_input"))
        .and_then(|input| input.get("command"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|command| !command.is_empty())?
        .to_string();
    let (exit_code, stdout, stderr) = match payload.get("tool_response") {
        Some(Value::Object(response)) => (
            bash_exit_code(payload, Some(response)),
            truncate(first_str(Some(response), &["stdout", "output"])),
            truncate(first_str(Some(response), &["stderr"])),
        ),
        Some(Value::String(output)) => (None, truncate(output.clone()), String::new()),
        _ => (None, String::new(), String::new()),
    };
    Some(CommandRecord {
        cwd: nonempty_str(payload.get("cwd")).map(str::to_string),
        exit_code,
        stdout,
        stderr,
        notes: "agent:codex".to_string(),
        command_parts: vec![command],
        capture_kind: "full".to_string(),
        agent: Some(Agent::Codex.as_str().to_string()),
    })
}

/// Gemini CLI `AfterTool` for `run_shell_command`. Its `tool_response.llmContent`
/// is text: `Output: <combined output>`, then `Error: …`, `Exit Code: N` (only
/// when non-zero), `Signal: …`, and process-id lines. A finished command with
/// none of `Exit Code`, `Error`, or `Signal` exited 0; cancelled, timed-out,
/// and backgrounded calls (which do not start with `Output:`) keep an unknown
/// exit.
fn gemini(payload: &serde_json::Map<String, Value>) -> Option<CommandRecord> {
    if payload.get("tool_name").and_then(Value::as_str) != Some("run_shell_command") {
        return None;
    }
    let input = as_object(payload.get("tool_input"));
    let command = input
        .and_then(|input| input.get("command"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|command| !command.is_empty())?
        .to_string();
    let base = nonempty_str(payload.get("cwd"));
    let cwd = match input.and_then(|input| nonempty_str(input.get("dir_path"))) {
        Some(dir) if std::path::Path::new(dir).is_absolute() => Some(dir.to_string()),
        Some(dir) => base.map(|base| std::path::Path::new(base).join(dir).display().to_string()),
        None => base.map(str::to_string),
    };
    let response = as_object(payload.get("tool_response"));
    let text = match response.and_then(|r| r.get("llmContent")) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str).or(part.as_str()))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    };

    let mut lines: Vec<&str> = text.lines().collect();
    let (mut exit_code, mut error, mut signal) = (None, Vec::new(), false);
    while let Some(last) = lines.last() {
        if let Some(code) = last.strip_prefix("Exit Code: ") {
            exit_code = code.trim().parse::<i64>().ok();
        } else if let Some(message) = last.strip_prefix("Error: ") {
            error.insert(0, message);
        } else if last.starts_with("Signal: ") {
            signal = true;
        } else if !last.starts_with("Process Group PGID: ")
            && !last.starts_with("Background PIDs: ")
        {
            break;
        }
        lines.pop();
    }
    let body = lines.join("\n");
    let (stdout, finished) = match body.strip_prefix("Output: ") {
        Some("(empty)") => (String::new(), true),
        Some(output) => (output.to_string(), true),
        None => (body, false),
    };
    if exit_code.is_none() && finished && error.is_empty() && !signal {
        exit_code = Some(0);
    }
    Some(CommandRecord {
        cwd,
        exit_code,
        stdout: truncate(stdout),
        stderr: truncate(error.join("\n")),
        notes: "agent:gemini".to_string(),
        command_parts: vec![command],
        capture_kind: "full".to_string(),
        agent: Some(Agent::Gemini.as_str().to_string()),
    })
}

/// Kiro's shell tools: `execute_bash` on macOS and Linux, `execute_pwsh` on
/// Windows (https://kiro.dev/docs/hooks/types/).
fn is_kiro_shell_tool(tool_name: Option<&Value>) -> bool {
    matches!(
        tool_name.and_then(Value::as_str),
        Some("execute_bash" | "execute_pwsh")
    )
}

/// A Kiro `PostToolUse` event for a shell tool. Kiro's docs give the event's
/// outer fields (`tool_name`, `tool_input`, `cwd`) and show `tool_response` as
/// `{success, result: [...]}` for a file read; they do not show it for a
/// shell command, and this has not been run against Kiro. So the exit code
/// is read only where a result item states one, and is otherwise unknown,
/// and the result is kept as text whatever its items are.
fn kiro(payload: &serde_json::Map<String, Value>) -> Option<CommandRecord> {
    if !is_kiro_shell_tool(payload.get("tool_name")) {
        return None;
    }
    let command = as_object(payload.get("tool_input"))
        .and_then(|input| input.get("command"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|command| !command.is_empty())?
        .to_string();
    let response = as_object(payload.get("tool_response"));
    let items: Vec<&Value> = match response.and_then(|response| response.get("result")) {
        Some(Value::Array(items)) => items.iter().collect(),
        Some(other) => vec![other],
        None => Vec::new(),
    };
    let stated = |names: &[&str]| {
        items
            .iter()
            .filter_map(|item| item.as_object())
            .find_map(|item| {
                names.iter().find_map(|name| match item.get(*name)? {
                    Value::Number(code) => code.as_i64(),
                    Value::String(code) => code.trim().parse().ok(),
                    _ => None,
                })
            })
    };
    let exit_code = stated(&["exit_status", "exit_code"]);
    let text = |names: &[&str]| {
        items
            .iter()
            .filter_map(|item| match item {
                Value::String(text) => names.contains(&"stdout").then(|| text.clone()),
                Value::Object(fields) => names
                    .iter()
                    .find_map(|name| fields.get(*name).and_then(Value::as_str))
                    .map(str::to_string),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let (out, err) = (text(&["stdout", "output"]), text(&["stderr"]));
    let failed = exit_code.map_or(
        response.is_some_and(|response| response.get("success") == Some(&Value::Bool(false))),
        |code| code != 0,
    );
    // With no separate error stream, a failed command's output is its error.
    let (stdout, stderr) = if failed && err.is_empty() {
        (String::new(), truncate(out))
    } else {
        (truncate(out), truncate(err))
    };
    Some(CommandRecord {
        cwd: nonempty_str(payload.get("cwd")).map(str::to_string),
        exit_code,
        stdout,
        stderr,
        notes: "agent:kiro".to_string(),
        command_parts: vec![command],
        capture_kind: "full".to_string(),
        agent: Some(Agent::Kiro.as_str().to_string()),
    })
}

/// Pi's shell tools. `powershell` is built from the same shell tool definition
/// as `bash`, so its input and `structuredContent` have the same fields.
fn is_pi_shell_tool(tool_name: Option<&Value>) -> bool {
    matches!(
        tool_name.and_then(Value::as_str),
        Some("bash" | "powershell")
    )
}

/// A Pi `tool_result` event for its `bash` or `powershell` tool, as the
/// MemoryWhale Pi extension forwards it, with the session's `cwd` added. Pi puts the exit
/// code and the full output in `structuredContent`; a command that timed out
/// or was aborted has neither, so its exit stays unknown and its output is
/// the text Pi showed the model. Pi merges the two streams, so the output of
/// a failed command is stored as its error text.
fn pi(payload: &serde_json::Map<String, Value>) -> Option<CommandRecord> {
    if !is_pi_shell_tool(payload.get("toolName")) {
        return None;
    }
    let command = as_object(payload.get("input"))
        .and_then(|input| input.get("command"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|command| !command.is_empty())?
        .to_string();
    let structured = as_object(payload.get("structuredContent"));
    let exit_code = structured
        .and_then(|result| result.get("exit_code"))
        .and_then(Value::as_i64);
    let output = match structured.and_then(|result| result.get("output")) {
        Some(Value::String(output)) => output.clone(),
        _ => payload
            .get("content")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
    };
    let failed = exit_code.map_or(boolish(payload.get("isError")), |code| code != 0);
    let (stdout, stderr) = if failed {
        (String::new(), truncate(output))
    } else {
        (truncate(output), String::new())
    };
    Some(CommandRecord {
        cwd: nonempty_str(payload.get("cwd")).map(str::to_string),
        exit_code,
        stdout,
        stderr,
        notes: "agent:pi".to_string(),
        command_parts: vec![command],
        capture_kind: "full".to_string(),
        agent: Some(Agent::Pi.as_str().to_string()),
    })
}

fn rho(payload: &Value) -> Option<CommandRecord> {
    let event = payload.get("event").and_then(Value::as_str);
    if event.is_some_and(|event| event != "after_tool_use") {
        return None;
    }
    let body = payload
        .get("payload")
        .and_then(Value::as_object)
        .or_else(|| payload.as_object())?;
    let tool = as_object(body.get("tool"));
    let tool_name = tool
        .and_then(|tool| tool.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if tool_name != "bash" && tool_name != "powershell" {
        return None;
    }

    let truncated = rho_truncated_fields(payload);
    let status = body.get("status").and_then(Value::as_str).unwrap_or("");
    let failed = !status.is_empty() && status != "succeeded";
    let command = if rho_field_truncated(&truncated, "payload.capability.shell_command") {
        String::new()
    } else {
        command_from(body)
    };
    if command.is_empty() && !failed {
        return None;
    }

    let cwd = if rho_field_truncated(&truncated, "workspace.root")
        || rho_field_truncated(&truncated, "payload.capability.working_directory")
    {
        None
    } else {
        cwd_from(payload, body)
    };
    // Rho reports a finished process's exit code and output tails in
    // `payload.process`. Older Rho sends only tool status and failure text,
    // which is not a process exit status, so the exit stays unknown there.
    let process = as_object(body.get("process"));
    let failure = as_object(body.get("failure"));
    let kind = if rho_field_truncated(&truncated, "payload.failure.kind") {
        String::new()
    } else {
        failure
            .and_then(|failure| failure.get("kind"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let message = if rho_field_truncated(&truncated, "payload.failure.message") {
        String::new()
    } else {
        failure
            .and_then(|failure| failure.get("message"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let mut notes = String::from("agent:rho");
    if !status.is_empty() {
        notes.push_str(" status:");
        notes.push_str(status);
    }
    if command.is_empty() {
        notes.push_str(" command:unknown");
    }

    let failure_text = truncate(if !kind.is_empty() && !message.is_empty() {
        format!("{kind}: {message}")
    } else if !kind.is_empty() {
        kind.clone()
    } else {
        message.clone()
    });

    let (exit_code, stdout, stderr) = match process {
        Some(process) => {
            // Shortened streams keep their last bytes, so they are still real
            // evidence; say so in notes rather than inside the stored stderr.
            if ["payload.process.stdout", "payload.process.stderr"]
                .iter()
                .any(|field| rho_field_truncated(&truncated, field))
            {
                notes.push_str(" output:tail");
            }
            if rho_used_field_truncated(payload, &truncated) {
                notes.push_str(" rho:truncated");
            }
            let exit_code = parse_exit_code(process.get("exit_code"));
            let mut stderr = truncate(first_str(Some(process), &["stderr"]));
            // A signal can end the process with no exit code and no output;
            // keep Rho's failure text then so the row still says why it failed.
            if exit_code.is_none() && stderr.is_empty() {
                stderr = failure_text;
            }
            (
                exit_code,
                truncate(first_str(Some(process), &["stdout"])),
                stderr,
            )
        }
        None => {
            let mut stderr = failure_text;
            if rho_used_field_truncated(payload, &truncated) {
                if !stderr.is_empty() {
                    stderr.push('\n');
                }
                stderr.push_str(RHO_TRUNCATION_NOTE);
            }
            (None, String::new(), stderr)
        }
    };

    Some(CommandRecord {
        cwd,
        exit_code,
        stdout,
        stderr,
        notes,
        command_parts: if command.is_empty() {
            vec![RHO_NO_COMMAND.to_string()]
        } else {
            vec![command]
        },
        capture_kind: "full".to_string(),
        agent: Some(Agent::Rho.as_str().to_string()),
    })
}

fn rho_truncated_fields(payload: &Value) -> Vec<String> {
    let Some(bounds) = payload.get("bounds") else {
        return Vec::new();
    };
    if !bounds
        .get("truncated")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return Vec::new();
    }
    bounds
        .get("fields")
        .and_then(Value::as_array)
        .map(|fields| {
            fields
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn rho_field_truncated(truncated: &[String], path: &str) -> bool {
    truncated.iter().any(|field| field == path)
}

fn rho_used_field_truncated(payload: &Value, truncated: &[String]) -> bool {
    if truncated.is_empty() {
        return false;
    }
    let body = payload
        .get("payload")
        .and_then(Value::as_object)
        .or_else(|| payload.as_object());
    let mut watched = vec![
        "workspace.root",
        "payload.capability.shell_command",
        "payload.capability.working_directory",
        "payload.failure.kind",
        "payload.failure.message",
    ];
    if body.is_some_and(|body| body.contains_key("capability")) {
        watched.push("payload.capability.executable");
        watched.push("payload.capability.arguments");
    }
    truncated
        .iter()
        .any(|field| watched.iter().any(|path| path == field))
}

fn command_from(body: &serde_json::Map<String, Value>) -> String {
    let cap = as_object(body.get("capability"));
    let shell = cap
        .and_then(|cap| cap.get("shell_command"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if !shell.is_empty() {
        return shell.to_string();
    }
    let mut parts = Vec::new();
    if let Some(exe) = cap
        .and_then(|cap| cap.get("executable"))
        .and_then(Value::as_str)
    {
        parts.push(exe.to_string());
    }
    if let Some(args) = cap
        .and_then(|cap| cap.get("arguments"))
        .and_then(Value::as_array)
    {
        parts.extend(args.iter().map(value_as_string));
    }
    parts.join(" ").trim().to_string()
}

fn cwd_from(payload: &Value, body: &serde_json::Map<String, Value>) -> Option<String> {
    let cap = as_object(body.get("capability"));
    if let Some(dir) = cap.and_then(|cap| nonempty_str(cap.get("working_directory"))) {
        return Some(dir.to_string());
    }
    payload
        .get("workspace")
        .and_then(Value::as_object)
        .and_then(|workspace| nonempty_str(workspace.get("root")))
        .map(str::to_string)
}

fn bash_exit_code(
    payload: &serde_json::Map<String, Value>,
    tool_response: Option<&serde_json::Map<String, Value>>,
) -> Option<i64> {
    for source in [Some(payload), tool_response].into_iter().flatten() {
        for key in ["exit_code", "exitCode", "return_code", "returnCode"] {
            if let Some(code) = parse_exit_code(source.get(key)) {
                return Some(code);
            }
        }
    }
    let error_text = payload
        .get("error")
        .map(value_as_string)
        .unwrap_or_default();
    let re = exit_code_re();
    let caps = re.captures(&error_text)?;
    parse_code_int(&caps[1])
}

fn parse_exit_code(value: Option<&Value>) -> Option<i64> {
    let value = value?;
    if value.is_null() {
        return None;
    }
    if let Some(n) = value.as_i64() {
        return valid_code(n);
    }
    if let Some(n) = value.as_u64() {
        return valid_code(n as i64);
    }
    let text = value.as_str()?.trim();
    if text.is_empty() {
        return None;
    }
    parse_code_int(text)
}

fn parse_code_int(text: &str) -> Option<i64> {
    valid_code(text.parse::<i64>().ok()?)
}

fn valid_code(code: i64) -> Option<i64> {
    (0..=255).contains(&code).then_some(code)
}

fn as_object(value: Option<&Value>) -> Option<&serde_json::Map<String, Value>> {
    value.and_then(Value::as_object)
}

fn nonempty_str(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn first_str(obj: Option<&serde_json::Map<String, Value>>, keys: &[&str]) -> String {
    let Some(obj) = obj else {
        return String::new();
    };
    for key in keys {
        if let Some(text) = nonempty_str(obj.get(*key)) {
            return text.to_string();
        }
    }
    String::new()
}

fn boolish(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(true)) => true,
        Some(Value::Number(n)) => n.as_i64() == Some(1),
        Some(Value::String(s)) => s == "true" || s == "1",
        _ => false,
    }
}

fn value_as_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn truncate(text: String) -> String {
    if text.len() <= MAX_OUTPUT {
        text
    } else {
        text.chars().take(MAX_OUTPUT).collect()
    }
}

fn exit_code_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)(?:exit(?:\s+|-)?code\s*[:=]?\s*|exited with code\s+)(\d+)")
            .expect("exit-code regex")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn claude(value: Value) -> Option<CommandRecord> {
        record_from_value(&value, Agent::Claude)
    }

    #[test]
    fn claude_powershell_tool_is_captured_like_bash() {
        let record = claude(json!({
            "hook_event_name": "PostToolUse", "cwd": "C:\\repo", "tool_name": "PowerShell",
            "tool_input": {"command": " Get-ChildItem missing "},
            "tool_response": {"stdout": "", "stderr": "not found", "interrupted": false, "exit_code": 1}
        }))
        .unwrap();
        assert_eq!(record.command_parts, vec!["Get-ChildItem missing"]);
        assert_eq!(record.exit_code, Some(1));
        assert_eq!(record.stderr, "not found");
        assert_eq!(record.cwd.as_deref(), Some("C:\\repo"));
        let before = br#"{"hook_event_name":"PreToolUse","tool_name":"PowerShell","tool_input":{"command":"cargo build"},"cwd":"C:\\repo"}"#;
        assert_eq!(
            before_command(before),
            Some(("cargo build".to_string(), Some("C:\\repo".to_string())))
        );
        assert!(claude(json!({"tool_name": "Read", "tool_input": {"command": "x"}})).is_none());
    }

    fn rho(value: Value) -> Option<CommandRecord> {
        record_from_value(&value, Agent::Rho)
    }

    fn codex_event(tool_name: &str, command: &str, response: Value) -> Value {
        json!({
            "session_id": "s1",
            "turn_id": "t1",
            "cwd": "/repo",
            "hook_event_name": "PostToolUse",
            "permission_mode": "default",
            "tool_name": tool_name,
            "tool_use_id": "call_1",
            "tool_input": {"command": command},
            "tool_response": response
        })
    }

    #[test]
    fn kiro_reads_shell_events_and_leaves_an_unstated_exit_unknown() {
        let event = |response: Value| {
            serde_json::json!({
                "hook_event_name": "PostToolUse", "cwd": "/work/app", "session_id": "s1",
                "tool_name": "execute_bash", "tool_input": {"command": " cargo test "},
                "tool_response": response,
            })
        };
        // The documented shape: success and a list of results.
        let plain = record_from_value(
            &event(serde_json::json!({"success": true, "result": ["ok\n"]})),
            Agent::Kiro,
        )
        .unwrap();
        assert_eq!(plain.command_parts, ["cargo test"]);
        assert_eq!((plain.exit_code, plain.stdout.as_str()), (None, "ok\n"));
        assert_eq!(
            (plain.cwd.as_deref(), plain.agent.as_deref()),
            (Some("/work/app"), Some("kiro"))
        );

        // A failure without an exit code keeps its output as the error.
        let failed = record_from_value(
            &event(serde_json::json!({"success": false, "result": ["error: boom"]})),
            Agent::Kiro,
        )
        .unwrap();
        assert_eq!(
            (failed.exit_code, failed.stderr.as_str()),
            (None, "error: boom")
        );

        // A result that states an exit code and streams is read as such.
        let stated = record_from_value(
            &event(serde_json::json!({"success": true,
                "result": [{"exit_status": "101", "stdout": "", "stderr": "linker not found"}]})),
            Agent::Kiro,
        )
        .unwrap();
        assert_eq!(
            (stated.exit_code, stated.stderr.as_str()),
            (Some(101), "linker not found")
        );

        let read = serde_json::json!({"tool_name": "read_file", "tool_input": {"path": "a.rs"}});
        assert!(record_from_value(&read, Agent::Kiro).is_none());
        assert_eq!(
            before_command(
                br#"{"hook_event_name":"PreToolUse","tool_name":"execute_bash","tool_input":{"command":" ls "},"cwd":"/w"}"#
            ),
            Some(("ls".to_string(), Some("/w".to_string())))
        );
    }

    #[test]
    fn pi_reads_shell_results_and_ignores_other_tools() {
        let event = |extra: Value| {
            let mut event = serde_json::json!({
                "toolName": "bash", "input": {"command": " cargo test "}, "cwd": "/work/app",
                "isError": false,
            });
            event
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            event
        };
        let passed = record_from_value(
            &event(serde_json::json!({"structuredContent": {"output": "ok\n", "exit_code": 0}})),
            Agent::Pi,
        )
        .unwrap();
        assert_eq!(passed.command_parts, ["cargo test"]);
        assert_eq!(
            (
                passed.exit_code,
                passed.stdout.as_str(),
                passed.stderr.as_str()
            ),
            (Some(0), "ok\n", "")
        );
        assert_eq!(
            (passed.cwd.as_deref(), passed.agent.as_deref()),
            (Some("/work/app"), Some("pi"))
        );

        // Pi merges the streams, so a failure's output is kept as its error.
        let failed = record_from_value(
            &event(serde_json::json!({"isError": true,
                "structuredContent": {"output": "error: boom\n", "exit_code": 101}})),
            Agent::Pi,
        )
        .unwrap();
        assert_eq!(
            (
                failed.exit_code,
                failed.stdout.as_str(),
                failed.stderr.as_str()
            ),
            (Some(101), "", "error: boom\n")
        );

        // A timeout has no structured result: the exit stays unknown.
        let timed_out = record_from_value(
            &event(serde_json::json!({"isError": true,
                "content": [{"type": "text", "text": "Command timed out after 5 seconds"}]})),
            Agent::Pi,
        )
        .unwrap();
        assert_eq!(timed_out.exit_code, None);
        assert_eq!(timed_out.stderr, "Command timed out after 5 seconds");

        // Pi's powershell tool carries the same fields as bash.
        let powershell = record_from_value(
            &event(serde_json::json!({"toolName": "powershell",
                "input": {"command": "Get-ChildItem"},
                "isError": true,
                "structuredContent": {"output": "access denied\n", "exit_code": 1}})),
            Agent::Pi,
        )
        .unwrap();
        assert_eq!(powershell.command_parts, ["Get-ChildItem"]);
        assert_eq!(
            (powershell.exit_code, powershell.stderr.as_str()),
            (Some(1), "access denied\n")
        );
        assert_eq!(
            before_command(
                br#"{"toolName":"powershell","input":{"command":" dir "},"cwd":"C:\\work"}"#
            ),
            Some(("dir".to_string(), Some("C:\\work".to_string())))
        );

        let read = serde_json::json!({"toolName": "read", "input": {"path": "a.rs"}});
        assert!(record_from_value(&read, Agent::Pi).is_none());
        assert!(record_from_value(
            &event(serde_json::json!({"input": {"command": "  "}})),
            Agent::Pi
        )
        .is_none());
    }

    fn gemini_event(command: &str, llm_content: &str) -> Value {
        json!({
            "session_id": "s1",
            "transcript_path": "/tmp/t.json",
            "cwd": "/repo",
            "hook_event_name": "AfterTool",
            "timestamp": "2026-10-06T00:00:00Z",
            "tool_name": "run_shell_command",
            "tool_input": {"command": command, "description": "build"},
            "tool_response": {"llmContent": llm_content, "returnDisplay": "", "error": null}
        })
    }

    #[test]
    fn gemini_reads_exit_code_and_output_from_llm_content() {
        let record = |command: &str, content: &str| {
            record_from_value(&gemini_event(command, content), Agent::Gemini).unwrap()
        };
        // Failure: Gemini adds `Exit Code` only when it is non-zero.
        let failed = record(
            "cargo build",
            "Output: error: linker `cc` not found\nExit Code: 101\nProcess Group PGID: 4242",
        );
        assert_eq!(failed.exit_code, Some(101));
        assert_eq!(failed.stdout, "error: linker `cc` not found");
        assert_eq!(failed.cwd.as_deref(), Some("/repo"));
        assert_eq!(failed.agent.as_deref(), Some("gemini"));
        assert_eq!(failed.notes, "agent:gemini");

        // Success has no Exit Code line; multi-line output survives.
        let ok = record("ls", "Output: a\nb\nProcess Group PGID: 7");
        assert_eq!((ok.exit_code, ok.stdout.as_str()), (Some(0), "a\nb"));
        assert_eq!(record("true", "Output: (empty)").stdout, "");

        // Spawn errors and signals have no reliable exit; neither do cancels.
        let spawn = record("nope", "Output: (empty)\nError: spawn nope ENOENT");
        assert_eq!(
            (spawn.exit_code, spawn.stderr.as_str()),
            (None, "spawn nope ENOENT")
        );
        assert_eq!(
            record("sleep 9", "Output: (empty)\nSignal: 15").exit_code,
            None
        );
        let cancelled = record(
            "sleep 9",
            "Command was cancelled by user before it could start.",
        );
        assert_eq!(cancelled.exit_code, None);

        // dir_path is relative to the session cwd.
        let mut event = gemini_event("make", "Output: ok");
        event["tool_input"]["dir_path"] = json!("sub");
        let sub = record_from_value(&event, Agent::Gemini).unwrap();
        // The product joins with the platform separator ("/repo\sub" on Windows).
        let expected_sub = std::path::Path::new("/repo").join("sub");
        assert_eq!(sub.cwd.as_deref(), expected_sub.to_str());

        let mut other = gemini_event("x", "Output: ok");
        other["tool_name"] = json!("read_file");
        assert!(record_from_value(&other, Agent::Gemini).is_none());
    }

    #[test]
    fn before_command_reads_shell_pre_run_payloads() {
        let payload = |tool: &str, command: &str| {
            serde_json::to_vec(&json!({
                "hook_event_name": "PreToolUse",
                "tool_name": tool,
                "cwd": "/work",
                "tool_input": {"command": command}
            }))
            .unwrap()
        };
        assert_eq!(
            before_command(&payload("Bash", " cargo build ")),
            Some(("cargo build".to_string(), Some("/work".to_string())))
        );
        assert_eq!(before_command(&payload("Read", "cargo build")), None);
        assert_eq!(before_command(&payload("Bash", "   ")), None);
        assert_eq!(before_command(b"not json"), None);
    }

    #[test]
    fn codex_records_bash_output_with_unknown_exit() {
        // Current Codex sends the combined output as a string, no exit code.
        let record = record_from_value(
            &codex_event(
                "Bash",
                " cargo build ",
                json!("error: linker `cc` not found\n"),
            ),
            Agent::Codex,
        )
        .unwrap();
        assert_eq!(record.command_parts, vec!["cargo build"]);
        assert_eq!(record.cwd.as_deref(), Some("/repo"));
        assert_eq!(record.exit_code, None);
        assert_eq!(record.stdout, "error: linker `cc` not found\n");
        assert_eq!(record.stderr, "");
        assert_eq!(record.notes, "agent:codex");
        assert_eq!(record.agent.as_deref(), Some("codex"));

        // The documented object form carries a real exit code.
        let record = record_from_value(
            &codex_event(
                "Bash",
                "cargo test",
                json!({"exit_code": 101, "stdout": "running 3 tests", "stderr": "error[E0308]"}),
            ),
            Agent::Codex,
        )
        .unwrap();
        assert_eq!(
            (
                record.exit_code,
                record.stdout.as_str(),
                record.stderr.as_str()
            ),
            (Some(101), "running 3 tests", "error[E0308]")
        );

        for skipped in [
            codex_event("apply_patch", "x", json!("ok")),
            codex_event("Bash", "   ", json!("ok")),
        ] {
            assert!(record_from_value(&skipped, Agent::Codex).is_none());
        }
    }

    #[test]
    fn claude_success_uses_stdout_and_zero_exit() {
        let record = claude(json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "Bash",
            "cwd": "/work",
            "tool_input": {"command": "cargo test"},
            "tool_response": {"stdout": "ok", "stderr": ""}
        }))
        .unwrap();
        assert_eq!(record.command_parts, ["cargo test"]);
        assert_eq!(record.cwd.as_deref(), Some("/work"));
        assert_eq!(record.stdout, "ok");
        assert_eq!(record.exit_code, Some(0));
        assert_eq!(record.notes, "agent:claude-code");
        assert_eq!(record.agent.as_deref(), Some("claude"));
    }

    #[test]
    fn claude_failure_parses_exit_code_from_error_text() {
        let record = claude(json!({
            "hook_event_name": "PostToolUseFailure",
            "tool_name": "Bash",
            "tool_input": {"command": "false"},
            "error": "Exit code 1"
        }))
        .unwrap();
        assert_eq!(record.stderr, "Exit code 1");
        assert_eq!(record.stdout, "");
        assert_eq!(record.exit_code, Some(1));
    }

    #[test]
    fn claude_failure_without_exit_code_omits_it() {
        let record = claude(json!({
            "hook_event_name": "PostToolUseFailure",
            "tool_name": "Bash",
            "tool_input": {"command": "false"},
            "error": "permission denied before launch"
        }))
        .unwrap();
        assert!(record.exit_code.is_none());
    }

    #[test]
    fn claude_ignores_non_bash_tools() {
        assert!(claude(json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "Read",
            "tool_input": {"command": "should-not-record"}
        }))
        .is_none());
    }

    #[test]
    fn rho_failed_call_without_command_preserves_tool_status() {
        let record = rho(json!({
            "schema_version": 2,
            "event": "after_tool_use",
            "workspace": {"root": "/work"},
            "payload": {
                "tool": {"name": "bash", "call_id": "call-1"},
                "status": "failed",
                "failure": {"kind": "tool", "message": "exit 1"},
                "duration_ms": 12
            }
        }))
        .unwrap();
        assert_eq!(record.command_parts, [RHO_NO_COMMAND]);
        assert_eq!(record.cwd.as_deref(), Some("/work"));
        assert_eq!(record.stderr, "tool: exit 1");
        assert!(record.exit_code.is_none());
        assert!(record.notes.contains("status:failed"));
        assert!(record.notes.contains("command:unknown"));
        assert_eq!(record.agent.as_deref(), Some("rho"));
    }

    #[test]
    fn rho_unavailable_without_command_preserves_status() {
        let record = rho(json!({
            "event": "after_tool_use",
            "payload": {
                "tool": {"name": "powershell"},
                "status": "unavailable",
                "failure": {"kind": "runtime_shutdown", "message": "host stopped"}
            }
        }))
        .unwrap();
        assert_eq!(record.command_parts, [RHO_NO_COMMAND]);
        assert_eq!(record.stderr, "runtime_shutdown: host stopped");
        assert!(record.exit_code.is_none());
        assert!(record.notes.contains("status:unavailable"));
    }

    #[test]
    fn rho_omits_truncated_workspace_and_failure_fields() {
        let record = rho(json!({
            "event": "after_tool_use",
            "workspace": {"root": "/very/long/path"},
            "bounds": {
                "truncated": true,
                "fields": ["workspace.root", "payload.failure.message"]
            },
            "payload": {
                "tool": {"name": "bash"},
                "status": "failed",
                "failure": {"kind": "tool", "message": "partial error text"}
            }
        }))
        .unwrap();
        assert!(record.cwd.is_none());
        assert_eq!(
            record.stderr,
            "tool\n[rho: upstream truncation; affected fields omitted]"
        );
    }

    #[test]
    fn rho_reads_shell_command_when_present() {
        let record = rho(json!({
            "event": "after_tool_use",
            "payload": {
                "tool": {"name": "bash"},
                "status": "succeeded",
                "capability": {
                    "working_directory": "/tmp",
                    "executable": "bash",
                    "arguments": ["-lc"],
                    "shell_command": "cargo test"
                }
            }
        }))
        .unwrap();
        assert_eq!(record.command_parts, ["cargo test"]);
        assert_eq!(record.cwd.as_deref(), Some("/tmp"));
        assert!(record.exit_code.is_none());
    }

    #[test]
    fn rho_process_result_supplies_exit_code_and_streams() {
        let event = |status: &str, process: Value, truncated: &[&str]| {
            json!({
                "event": "after_tool_use",
                "bounds": {"truncated": !truncated.is_empty(), "fields": truncated},
                "payload": {
                    "tool": {"name": "bash"},
                    "capability": {"working_directory": "/w", "shell_command": "cargo test"},
                    "process": process,
                    "status": status,
                    "failure": {"kind": "execution", "message": "stdout:\nout\n\ntime: 0.1s  exit code: 101"}
                }
            })
        };
        let cases = [
            (
                event(
                    "failed",
                    json!({"exit_code": 101, "stdout": "out", "stderr": "error[E0308]"}),
                    &[],
                ),
                (Some(101), "out", "error[E0308]", "agent:rho status:failed"),
            ),
            (
                event(
                    "succeeded",
                    json!({"exit_code": 0, "stdout": "ok", "stderr": ""}),
                    &[],
                ),
                (Some(0), "ok", "", "agent:rho status:succeeded"),
            ),
            (
                event(
                    "failed",
                    json!({"exit_code": null, "stdout": "", "stderr": ""}),
                    &[],
                ),
                (
                    None,
                    "",
                    "execution: stdout:\nout\n\ntime: 0.1s  exit code: 101",
                    "agent:rho status:failed",
                ),
            ),
            (
                event(
                    "failed",
                    json!({"exit_code": 1, "stdout": "", "stderr": "…tail error"}),
                    &["payload.process.stderr"],
                ),
                (
                    Some(1),
                    "",
                    "…tail error",
                    "agent:rho status:failed output:tail",
                ),
            ),
        ];
        for (payload, (exit_code, stdout, stderr, notes)) in cases {
            let record = rho(payload).unwrap();
            assert_eq!(
                (
                    record.exit_code,
                    record.stdout.as_str(),
                    record.stderr.as_str(),
                    record.notes.as_str()
                ),
                (exit_code, stdout, stderr, notes)
            );
        }
    }

    #[test]
    fn rho_skips_successful_calls_without_command() {
        assert!(rho(json!({
            "event": "after_tool_use",
            "payload": {
                "tool": {"name": "bash"},
                "status": "succeeded"
            }
        }))
        .is_none());
    }

    #[test]
    fn named_client_does_not_parse_the_other_payload() {
        let claude_payload = json!({
            "hook_event_name": "PostToolUse",
            "tool_name": "Bash",
            "tool_input": {"command": "cargo test"}
        });
        assert!(record_from_value(&claude_payload, Agent::Rho).is_none());

        let rho_payload = json!({
            "event": "after_tool_use",
            "payload": {
                "tool": {"name": "bash"},
                "status": "failed",
                "failure": {"kind": "tool", "message": "exit 1"}
            }
        });
        assert!(record_from_value(&rho_payload, Agent::Claude).is_none());
    }
}
