use std::env;
use std::io::{self, Read};

use memorywhale_cli::agent_hook::Agent;

fn main() {
    if let Err(err) = run() {
        eprintln!("mw-remember: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut cwd: Option<String> = env::current_dir()
        .ok()
        .and_then(|path| path.to_str().map(ToOwned::to_owned));
    let mut exit_code: Option<i64> = None;
    let mut stdout = String::new();
    let mut stderr = String::new();
    let mut notes = String::new();
    let mut command_parts = Vec::new();
    let mut capture_kind = "full".to_string();
    let mut from_hook: Option<Agent> = None;
    let mut before_hook: Option<Agent> = None;
    let mut record_flags = false;

    let mut args = env::args().skip(1).peekable();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                print_help();
                return Ok(());
            }
            "--from-hook" => {
                let name = args.next().ok_or_else(|| {
                    "mw-remember --from-hook requires claude, codex, gemini, kiro, pi, rho, cursor, or codewhale"
                        .to_string()
                })?;
                from_hook = Some(Agent::parse(&name).ok_or_else(|| {
                    format!("unknown hook client {name:?}; use claude, codex, gemini, kiro, pi, rho, cursor, or codewhale")
                })?);
            }
            "--before-hook" => {
                let name = args.next().ok_or_else(|| {
                    "mw-remember --before-hook requires claude, codex, kiro, or pi".to_string()
                })?;
                before_hook = Some(
                    Agent::parse(&name)
                        .filter(|agent| matches!(agent, Agent::Claude | Agent::Codex | Agent::Kiro | Agent::Pi))
                        .ok_or_else(|| {
                            format!(
                                "unknown pre-run hook client {name:?}; use claude, codex, kiro, or pi"
                            )
                        })?,
                );
            }
            "--cwd" => {
                record_flags = true;
                cwd = args.next();
            }
            "--exit-code" | "--exit" => {
                record_flags = true;
                exit_code = args.next().and_then(|value| value.parse::<i64>().ok());
            }
            "--stdout" => {
                record_flags = true;
                stdout = args.next().unwrap_or_default();
            }
            "--stderr" => {
                record_flags = true;
                stderr = args.next().unwrap_or_default();
            }
            "--notes" => {
                record_flags = true;
                notes = args.next().unwrap_or_default();
            }
            "--capture-kind" => {
                record_flags = true;
                capture_kind = args.next().unwrap_or_else(|| "full".to_string());
            }
            "--command-from-env" => {
                // The whole command line, read from the named environment
                // variable. The cmd.exe (Clink) hook uses this so the line
                // never has to survive cmd.exe's quoting rules.
                record_flags = true;
                let name = args
                    .next()
                    .ok_or_else(|| "--command-from-env requires a variable name".to_string())?;
                let line = env::var(&name)
                    .map_err(|_| format!("environment variable {name:?} is not set"))?;
                command_parts.push(line);
            }
            "--" => {
                command_parts.extend(args);
                break;
            }
            value if value.starts_with("--") => {
                return Err(format!("unknown option {value:?}; run mw-remember --help"));
            }
            value => command_parts.push(value.to_string()),
        }
    }

    if let Some(agent) = from_hook {
        if record_flags || !command_parts.is_empty() {
            return Err("mw-remember --from-hook cannot be mixed with other options".to_string());
        }
        run_from_hook(agent);
        return Ok(());
    }
    if let Some(agent) = before_hook {
        if record_flags || !command_parts.is_empty() {
            return Err("mw-remember --before-hook cannot be mixed with other options".to_string());
        }
        run_before_hook(agent);
        return Ok(());
    }

    let run_id =
        memorywhale_cli::remember::remember_command(memorywhale_cli::remember::CommandRecord {
            cwd,
            exit_code,
            stdout,
            stderr,
            notes,
            command_parts,
            capture_kind,
            agent: None,
        })?;
    if let Some(run_id) = run_id {
        println!("remembered command run #{run_id}");
    }
    Ok(())
}

/// Agent hooks must never fail the tool call. Parse stdin JSON and record
/// what we can; ignore empty, unknown, or broken payloads.
fn run_from_hook(agent: Agent) {
    if agent == Agent::Codewhale {
        run_codewhale_hook();
        return;
    }
    if agent == Agent::Cursor {
        run_cursor_hook();
        return;
    }
    let mut buf = Vec::new();
    if io::stdin().read_to_end(&mut buf).is_err() {
        return;
    }
    let Some(record) = memorywhale_cli::agent_hook::record_from_slice(&buf, agent) else {
        return;
    };
    let Ok(Some(run_id)) = memorywhale_cli::remember::remember_command(record) else {
        return;
    };
    if matches!(agent, Agent::Claude | Agent::Codex | Agent::Gemini) {
        claude_feedback(&buf, run_id);
    }
}

/// A pre-run hook must never fail the tool call. It stops one, once, only
/// when a saved lesson names text in the command (Claude Code shows the
/// reason to the model, which rewrites; the same command sent again runs).
/// Otherwise it prints a context note when MemoryWhale has a saved lesson or
/// a confirmed fix for a recent failure of the same program here.
fn run_before_hook(agent: Agent) {
    if env::var("MEMORYWHALE_HOOK_FEEDBACK").is_ok_and(|v| v == "0") {
        return;
    }
    let mut buf = Vec::new();
    if io::stdin().read_to_end(&mut buf).is_err() {
        return;
    }
    let Some((command, cwd)) = memorywhale_cli::agent_hook::before_command(&buf) else {
        return;
    };
    let Ok(conn) = memorywhale_cli::database_path()
        .and_then(|path| memorywhale_cli::storage::open_path(&path))
    else {
        return;
    };
    // Claude Code and Codex take the same denial and both give its reason to
    // the model (Codex as "Command blocked by PreToolUse hook: <reason>").
    if let Some(reason) = memorywhale_cli::lesson_before(&conn, &command) {
        println!(
            "{}",
            serde_json::json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "deny",
                    "permissionDecisionReason": reason
                }
            })
        );
        return;
    }
    // Pi's `tool_call` can stop a call but cannot hand the model a note, so
    // none is made for it: a note nobody reads would still count as shown.
    if agent == Agent::Pi {
        return;
    }
    if let Some(note) = memorywhale_cli::recall_before(&conn, &command, cwd.as_deref()) {
        println!(
            "{}",
            serde_json::json!({
                "hookSpecificOutput": { "hookEventName": "PreToolUse", "additionalContext": note }
            })
        );
    }
}

/// The note for the agent about the command it just ran (see
/// `memorywhale_cli::hook_feedback`). `None` when there is nothing to say, on
/// any error, or when `MEMORYWHALE_HOOK_FEEDBACK=0` turns it off.
fn feedback_note(run_id: i64) -> Option<String> {
    if env::var("MEMORYWHALE_HOOK_FEEDBACK").is_ok_and(|v| v == "0") {
        return None;
    }
    memorywhale_cli::database_path()
        .and_then(|path| memorywhale_cli::storage::open_path(&path))
        .and_then(|conn| memorywhale_cli::hook_feedback(&conn, run_id))
        .ok()
        .flatten()
}

/// Claude Code, Codex, and Gemini CLI read the note from
/// `hookSpecificOutput.additionalContext` (https://developers.openai.com/codex/hooks,
/// https://geminicli.com/docs/hooks/reference).
fn claude_feedback(payload: &[u8], run_id: i64) {
    let event = serde_json::from_slice::<serde_json::Value>(payload)
        .ok()
        .and_then(|v| v.get("hook_event_name")?.as_str().map(str::to_owned));
    let Some(event) = event else { return };
    if let Some(note) = feedback_note(run_id) {
        println!(
            "{}",
            serde_json::json!({
                "hookSpecificOutput": { "hookEventName": event, "additionalContext": note }
            })
        );
    }
}

fn run_codewhale_hook() {
    use memorywhale_cli::agent_hook::codewhale::{record_from_slice, MAX_HOOK_BYTES};
    let mut bytes = Vec::new();
    if io::stdin()
        .take(MAX_HOOK_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        cursor_diagnostic("could not read Codewhale receipt; event skipped");
        return;
    }
    if !env::var_os("MEMORYWHALE_DATA_DIR")
        .is_some_and(|path| std::path::Path::new(&path).is_absolute())
    {
        cursor_diagnostic(
            "Codewhale capture requires an explicit absolute MEMORYWHALE_DATA_DIR; event skipped",
        );
        return;
    }
    match record_from_slice(&bytes) {
        Ok(Some(record)) => {
            if !record
                .cwd
                .as_deref()
                .is_some_and(|cwd| std::path::Path::new(cwd).is_dir())
            {
                cursor_diagnostic("Codewhale execution cwd unavailable locally; event skipped to preserve capture policy");
                return;
            }
            if memorywhale_cli::remember::remember_command(record).is_err() {
                cursor_diagnostic("Codewhale execution could not be recorded");
            }
        }
        Ok(None) => (),
        Err(message) => cursor_diagnostic(message),
    }
}

fn run_cursor_hook() {
    use memorywhale_cli::agent_hook::{cursor_record_from_slice, MAX_CURSOR_HOOK_BYTES};
    let mut bytes = Vec::new();
    if io::stdin()
        .take(MAX_CURSOR_HOOK_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        cursor_diagnostic("could not read Cursor hook input; event skipped");
        return;
    }
    match cursor_record_from_slice(&bytes) {
        Ok(Some(record)) => {
            if !record
                .cwd
                .as_deref()
                .is_some_and(|cwd| std::path::Path::new(cwd).is_dir())
            {
                cursor_diagnostic(
                    "Cursor cwd is unavailable locally; event skipped to preserve capture policy",
                );
                return;
            }
            match memorywhale_cli::remember::remember_command(record) {
                // postToolUse and postToolUseFailure both accept
                // `additional_context`: https://cursor.com/docs/agent/hooks
                Ok(Some(run_id)) => {
                    if let Some(note) = feedback_note(run_id) {
                        println!("{}", serde_json::json!({ "additional_context": note }));
                    }
                }
                Ok(None) => (),
                Err(_) => cursor_diagnostic("Cursor event could not be recorded"),
            }
        }
        Ok(None) => (),
        Err(message) => cursor_diagnostic(message),
    }
}

// Normal observation stays silent. Debug output is explicit and contains only
// fixed diagnostics, never the captured command, output, path, or storage error.
fn cursor_diagnostic(message: &'static str) {
    if env::var_os("MEMORYWHALE_HOOK_DIAGNOSTICS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        eprintln!("mw-remember: {message}");
    }
}

fn print_help() {
    println!(
        "mw-remember --cwd <path> --exit-code <code> --stdout <text> --stderr <text> --notes <text> --capture-kind <full|hook> -- <command> [args...]\n\
         mw-remember [options] --command-from-env <VAR>   take the whole command line from environment variable VAR\n\
         mw-remember --from-hook claude|codex|gemini|kiro|pi|rho|cursor|codewhale   read that client's hook JSON from stdin\n\
         mw-remember --before-hook claude|codex|kiro|pi   warn before a command that failed here and has a known fix (pi: stop only)"
    );
}
