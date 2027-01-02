// mw: automatic whole-session terminal recorder for MemoryWhale.
//
// Starts your $SHELL inside a recorded subshell (via the system `script` tool),
// captures every command and all output until you `exit`, then stores the
// session in the same local SQLite DB as mw-remember:
//   <data_local>/MemoryWhale/memorywhale.sqlite3   (sessions table + cleaned transcript)
//   <data_local>/MemoryWhale/sessions/             (raw transcript files)
//
// Everything is stored locally and never uploaded.
//
// Usage:
//   mw                                  # record a session, exit the subshell to stop
//   mw --notes "debugging the Jetson build"

use chrono::{DateTime, Utc};
use memorywhale_core::engine::MemoryEngine;
use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use std::env;
use std::fs;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::thread;
use std::time::Duration;

#[path = "mw/insights.rs"]
mod insights;
#[path = "mw/prompt.rs"]
mod prompt;
#[path = "mw/transfer.rs"]
mod transfer;

const LIVE_SYNC_INTERVAL_SECS: u64 = 2;

fn main() {
    if let Err(err) = run() {
        eprintln!("mw: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let raw_args: Vec<String> = env::args().skip(1).collect();
    match raw_args.first().map(String::as_str) {
        Some("--version") | Some("-V") => {
            println!("mw {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("recap" | "health" | "preview" | "onboard") => return insights::run(&raw_args),
        Some("show") => return show_session(&raw_args[1..]),
        Some("case") => return case_file_cmd(&raw_args[1..]),
        Some("list") => return list_sessions(&raw_args[1..]),
        Some("timeline") => return project_timeline(&raw_args[1..]),
        Some("mark") => return mark_bookmark(&raw_args[1..]),
        Some("remember") => return remember_cmd(&raw_args[1..]),
        Some("memory") => return memory_lifecycle_cmd(&raw_args[1..]),
        Some("knowledge") => return knowledge_cmd(&raw_args[1..]),
        Some("playbook") => return playbook_cmd(&raw_args[1..]),
        Some("rm") => return rm_memory(&raw_args[1..]),
        Some("prune") => return prune_cmd(&raw_args[1..]),
        Some("retention") => return retention_cmd(&raw_args[1..]),
        Some("audit") => return audit_cmd(),
        Some("share") => return share_cmd(&raw_args[1..]),
        Some("discard") => return discard_cmd(),
        Some("replay") => return replay_command(&raw_args[1..]),
        Some("compare") => return compare_command_runs(&raw_args[1..]),
        Some("recipe") => return recipe_cmd(&raw_args[1..]),
        Some("demo") => return seed_demo(),
        Some("export") => return export_memory(&raw_args[1..]),
        Some("handoff") => return handoff_cmd(&raw_args[1..]),
        Some("import") => return import_memory(&raw_args[1..]),
        Some("push") => return push_memory(&raw_args[1..]),
        Some("pull") => return pull_memory(&raw_args[1..]),
        Some("checkpoint") => {
            return memorywhale_cli::checkpoint::run(&database_path()?, &raw_args[1..])
        }
        Some("snapshot") => return snapshot_cmd(&raw_args[1..]),
        Some("context") => return context_cmd(&raw_args[1..]),
        Some("hint") => return hint_cmd(&raw_args[1..]),
        Some("recall") => return recall_cmd(&raw_args[1..]),
        Some("turns") => return turns_cmd(&raw_args[1..]),
        Some("agent") => return agent_cmd(&raw_args[1..]),
        Some("prompt") => return prompt::run(&raw_args[1..]),
        Some("ask") => return ask_cmd(&raw_args[1..]),
        Some("search") => return search_memory(&raw_args[1..]),
        Some("feedback") => return feedback_cmd(&raw_args[1..]),
        Some("contradictions") => return contradictions_cmd(&raw_args[1..]),
        Some("explain") => return explain_cmd(&raw_args[1..]),
        Some("link") => return link_cmd(&raw_args[1..]),
        Some("unlink") => return unlink_cmd(&raw_args[1..]),
        Some("links") => return links_cmd(&raw_args[1..]),
        Some("pet") => return pet_cmd(&raw_args[1..]),
        Some("tui") => {
            return memorywhale_cli::tui::run(raw_args.get(1).is_some_and(|a| a == "--pick"))
        }
        Some("sync-mempalace") => return sync_mempalace(&raw_args[1..]),
        Some("git-fix") => return git_fix_cmd(&raw_args[1..]),
        Some("doctor") => {
            return match &raw_args[1..] {
                [] => doctor(false),
                [arg] if arg == "--json" => doctor(true),
                [arg] if arg == "capture" => capture_doctor(),
                _ => Err("usage: mw doctor [--json | capture]".into()),
            }
        }
        Some("global") => return global_cmd(&raw_args[1..]),
        Some("status") => return global_status(),
        Some("hooks") => return hooks_cmd(&raw_args[1..]),
        Some("integrate") => return integrate_cmd(&raw_args[1..]),
        Some("github") => return github_cmd(&raw_args[1..]),
        Some("--help") | Some("-h") => {
            print_help();
            return Ok(());
        }
        _ => {}
    }

    if raw_args.is_empty() {
        first_run_welcome()?;
    }

    let mut notes = String::new();
    let mut live = false;
    let mut shell = None;
    let mut iter = raw_args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--notes" => notes = iter.next().unwrap_or_default(),
            "--live" | "--autosave" => live = true,
            "--shell" => {
                shell = Some(
                    iter.next()
                        .ok_or("--shell needs a shell, e.g. --shell cmd")?,
                )
            }
            value if value.starts_with("--") => {
                return Err(format!("unknown option {value:?}; run mw --help"));
            }
            value => return Err(format!("unexpected argument {value:?}; run mw --help")),
        }
    }
    record_session(append_environment_tags(notes), live, shell)
}

fn compare_command_runs(args: &[String]) -> Result<(), String> {
    if args.len() != 2 {
        return Err("usage: mw compare <run-id> <run-id>".to_string());
    }
    let left: i64 = args[0]
        .parse()
        .map_err(|_| format!("invalid run id: {}", compare_text(&args[0])))?;
    let right: i64 = args[1]
        .parse()
        .map_err(|_| format!("invalid run id: {}", args[1]))?;
    let conn = memorywhale_cli::storage::open()?;
    let sql = "SELECT id, command, argv_json, cwd, exit_code, stdout, stderr, created_at,
                      agent, capture_kind, repository_id, repository_name, worktree_root, notes,
                      error_fingerprint
               FROM command_runs WHERE id = ?1";
    let load = |id| {
        conn.query_row(sql, [id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<i64>>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, Option<String>>(8)?,
                row.get::<_, String>(9)?,
                row.get::<_, Option<String>>(10)?,
                row.get::<_, Option<String>>(11)?,
                row.get::<_, Option<String>>(12)?,
                row.get::<_, String>(13)?,
                row.get::<_, Option<String>>(14)?,
            ))
        })
        .map_err(|e| format!("could not load command_run {id}: {e}"))
    };
    let a = load(left)?;
    let b = load(right)?;
    println!(
        "Comparing command_run {} and {} (descriptive only; no causality inferred)",
        left, right
    );
    let fields = [
        ("command", compare_text(&a.1), compare_text(&b.1)),
        ("args", compare_text(&a.2), compare_text(&b.2)),
        ("cwd", compare_opt(&a.3), compare_opt(&b.3)),
        ("exit_code", compare_opt(&a.4), compare_opt(&b.4)),
        ("stdout", compare_text(&a.5), compare_text(&b.5)),
        ("stderr", compare_text(&a.6), compare_text(&b.6)),
        ("timestamp", compare_text(&a.7), compare_text(&b.7)),
        ("agent", compare_opt(&a.8), compare_opt(&b.8)),
        ("capture_kind", compare_text(&a.9), compare_text(&b.9)),
        ("repository_id", compare_opt(&a.10), compare_opt(&b.10)),
        ("repository_name", compare_opt(&a.11), compare_opt(&b.11)),
        ("worktree_root", compare_opt(&a.12), compare_opt(&b.12)),
        ("notes", compare_text(&a.13), compare_text(&b.13)),
        ("error_fingerprint", compare_opt(&a.14), compare_opt(&b.14)),
    ];
    for (name, av, bv) in fields {
        println!("\n{name}:\n  [{}] {av}\n  [{}] {bv}", left, right);
        if av != bv {
            println!("  DIFFERENT");
        }
    }
    Ok(())
}

/// Stored output is untrusted terminal content. Keep normal capture redaction
/// and truncation, but remove CSI/OSC controls before printing it.
fn compare_text(value: &str) -> String {
    let redacted = memorywhale_cli::sanitize_capture(value);
    let controls = Regex::new(
        r"(?:\x1b\[|\x{009b})[0-?]*[ -/]*[@-~]|(?:\x1b\]|\x{009d})[^\x07\x1b\x{009c}]*(?:\x07|\x1b\\|\x{009c})",
    )
    .expect("valid terminal control pattern")
    .replace_all(&redacted, "");
    let clean: String = controls
        .chars()
        .filter(|c| matches!(c, '\n' | '\t') || !c.is_control())
        .collect();
    memorywhale_cli::truncate_capture(&memorywhale_cli::sanitize_capture(&clean), 20_000)
}

fn compare_opt<T: std::fmt::Display>(value: &Option<T>) -> String {
    compare_text(&format_opt(value))
}

fn format_opt<T: std::fmt::Display>(value: &Option<T>) -> String {
    value
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_else(|| "<none>".to_string())
}

fn case_file_cmd(args: &[String]) -> Result<(), String> {
    let conn = memorywhale_cli::storage::open()?;
    match args.first().map(String::as_str) {
        Some("create") => memorywhale_cli::case_files::create(&conn, &args[1..]),
        Some("list") => memorywhale_cli::case_files::list(&conn),
        Some("show") | Some("export") => {
            let id: i64 = args
                .get(1)
                .ok_or("missing case file id")?
                .parse()
                .map_err(|_| "invalid case file id")?;
            if args[0] == "show" {
                memorywhale_cli::case_files::show(&conn, id)
            } else {
                memorywhale_cli::case_files::export(&conn, id, &args[2..])
            }
        }
        _ => Err("usage: mw case create|show|list|export".into()),
    }
}

/// How to end a recorded shell: Ctrl-D does nothing in PowerShell or cmd.
const EXIT_HINT: &str = if cfg!(windows) {
    "`exit`"
} else {
    "`exit` (or Ctrl-D)"
};

/// The shell a session records: `$SHELL` on Unix (run by `script`); on
/// Windows `--shell`, else the shell `mw` was started from, else pwsh or
/// Windows PowerShell (run in a pseudo-console).
#[cfg(windows)]
fn session_shell(requested: Option<String>) -> Result<String, String> {
    Ok(requested.unwrap_or_else(memorywhale_cli::conpty::default_shell))
}

#[cfg(not(windows))]
fn session_shell(requested: Option<String>) -> Result<String, String> {
    if requested.is_some() {
        return Err("--shell is only used on Windows; on this system mw records $SHELL".into());
    }
    Ok(env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string()))
}

fn record_session(notes: String, live: bool, shell: Option<String>) -> Result<(), String> {
    let shell = session_shell(shell)?;
    let cwd = env::current_dir()
        .ok()
        .and_then(|path| path.to_str().map(ToOwned::to_owned));
    let repository = cwd
        .as_deref()
        .and_then(memorywhale_cli::repository::discover);

    // Capture gate for this directory, resolved before anything is recorded.
    let gate = memorywhale_cli::capture_rule_for(cwd.as_deref());
    if !gate.mode.stores_anything() {
        return run_unrecorded_shell(&shell, &gate.source);
    }
    let store_output = gate.mode.stores_output();

    let started_at = Utc::now().to_rfc3339();
    let sessions_dir = sessions_dir()?;
    fs::create_dir_all(&sessions_dir)
        .map_err(|err| format!("failed to create sessions dir: {err}"))?;
    // commands-only: `script` still needs somewhere to write, but it goes to a
    // scratch file outside the memory directory and is deleted on exit, so no
    // output survives anywhere.
    let transcript_path = if store_output {
        sessions_dir.join(format!("session-{}.log", started_at.replace(':', "-")))
    } else {
        env::temp_dir().join(format!("mw-scratch-{}.log", started_at.replace(':', "-")))
    };
    let transcript_str = transcript_path
        .to_str()
        .ok_or_else(|| "transcript path is not valid UTF-8".to_string())?
        .to_string();

    if store_output {
        eprintln!("mw: recording session to {transcript_str}");
    } else {
        eprintln!(
            "mw: capture is commands-only here ({}) — no output will be stored.",
            gate.source
        );
    }
    if live {
        eprintln!(
            "mw: live autosave is on; the dashboard/SQLite row updates every {LIVE_SYNC_INTERVAL_SECS}s."
        );
    }
    eprintln!("mw: type {EXIT_HINT} to stop recording.\n");

    let live_session = if live {
        let id = insert_live_session(&SessionDraft {
            shell: &shell,
            cwd: cwd.as_deref(),
            repository: repository.as_ref(),
            transcript_path: &transcript_str,
            notes: &notes,
            started_at: &started_at,
            store_output,
        })?;
        // If our parent dies while `script` is still running, finalize this row
        // as `interrupted` immediately instead of leaving it stranded as
        // `recording` until the dashboard's next-startup recovery. Installed
        // before any other thread so the SIGTERM mask (Linux) covers them.
        #[cfg(unix)]
        {
            let death_path = transcript_path.clone();
            // Honours the directory's capture mode: under commands-only the
            // interrupted row is finalized without storing transcript output,
            // same as the normal finish path.
            memorywhale_cli::guard_parent_death(move || {
                let ended_at = Utc::now().to_rfc3339();
                let _ = update_session_from_transcript(
                    id,
                    &death_path,
                    &ended_at,
                    "interrupted",
                    store_output,
                );
            });
        }
        // Windows: closing the console window (or logging off) finalizes the
        // row the same way; the shell itself dies with mw's job object.
        #[cfg(windows)]
        {
            let close_path = transcript_path.clone();
            memorywhale_cli::conpty::guard_interruption(move || {
                let ended_at = Utc::now().to_rfc3339();
                let _ = update_session_from_transcript(
                    id,
                    &close_path,
                    &ended_at,
                    "interrupted",
                    store_output,
                );
            });
        }
        let sync = start_live_sync(id, transcript_path.clone(), store_output);
        Some((id, sync))
    } else {
        None
    };

    let exit_code = run_recorder(&shell, &transcript_path, &transcript_str, live)?;

    let ended_at = Utc::now().to_rfc3339();
    let live_session = if let Some((id, sync)) = live_session {
        sync.stop.store(true, Ordering::SeqCst);
        let _ = sync.handle.join();
        Some(id)
    } else {
        None
    };

    // `mw discard`, run inside the shell, leaves a marker next to the transcript.
    let discard_marker = PathBuf::from(format!("{transcript_str}.discarded"));
    if discard_marker.exists() {
        let _ = fs::remove_file(&discard_marker);
        let _ = fs::remove_file(&transcript_path);
        if let Some(id) = live_session {
            if let Ok(conn) = open_session_db() {
                let _ = conn.execute("DELETE FROM sessions WHERE id = ?1", params![id]);
            }
        }
        eprintln!("mw: session discarded — nothing saved.");
        return Ok(());
    }

    if !transcript_path.exists() {
        // `script` never produced a transcript (e.g. it failed to launch).
        if let Some(id) = live_session {
            if let Ok(conn) = open_session_db() {
                let _ = conn.execute("DELETE FROM sessions WHERE id = ?1", params![id]);
            }
        }
        eprintln!("mw: recording produced no transcript — nothing saved.");
        return Ok(());
    }
    let (id, byte_count) = if let Some(id) = live_session {
        let byte_count = update_session_from_transcript(
            id,
            &transcript_path,
            &ended_at,
            "finished",
            store_output,
        )?;
        (id, byte_count)
    } else {
        insert_finished_session(
            &SessionDraft {
                shell: &shell,
                cwd: cwd.as_deref(),
                repository: repository.as_ref(),
                transcript_path: &transcript_str,
                notes: &notes,
                started_at: &started_at,
                store_output,
            },
            &transcript_path,
            &ended_at,
        )?
    };
    if !store_output {
        let _ = fs::remove_file(&transcript_path);
    }

    let exit_note = match exit_code {
        Some(code) => format!("shell exited with code {code}"),
        None => "shell terminated by signal".to_string(),
    };
    eprintln!("\nmw: recorded session #{id} ({byte_count} bytes, {exit_note}) -> {transcript_str}");
    Ok(())
}

/// Run `shell` interactively and record its terminal stream to
/// `transcript_path`; returns the shell's exit code (None: killed by a signal).
/// MW_RECORDING is set so the recorded shell's global-recording hook sees the
/// guard and does not start a nested recording, however this session was
/// launched; MW_TRANSCRIPT lets `mw discard`, run inside the recorded shell,
/// find and remove this transcript so the session is thrown away on exit.
#[cfg(not(windows))]
fn run_recorder(
    _shell: &str,
    transcript_path: &Path,
    transcript_str: &str,
    live: bool,
) -> Result<Option<i32>, String> {
    // `script -q <file>` runs $SHELL interactively and records all I/O to <file>
    // on both macOS (BSD script) and Linux (util-linux script).
    let mut script = Command::new("script");
    script.arg("-q");
    if live && env::consts::OS == "linux" {
        script.arg("-f");
    }
    let status = script
        .arg(transcript_path)
        .env("MW_RECORDING", "1")
        .env("MW_TRANSCRIPT", transcript_str)
        .status()
        .map_err(|err| format!("failed to launch `script` (is it installed?): {err}"))?;
    Ok(status.code())
}

/// Windows: the shell runs in a pseudo-console (ConPTY) that `mw` relays and
/// copies to the transcript, which is written unbuffered, so `--live` needs
/// nothing extra. The shell inherits MW_RECORDING/MW_TRANSCRIPT from us.
#[cfg(windows)]
fn run_recorder(
    shell: &str,
    transcript_path: &Path,
    transcript_str: &str,
    _live: bool,
) -> Result<Option<i32>, String> {
    env::set_var("MW_RECORDING", "1");
    env::set_var("MW_TRANSCRIPT", transcript_str);
    let args = memorywhale_cli::conpty::shell_args(shell);
    let code = memorywhale_cli::conpty::record(shell, &args, transcript_path)?;
    Ok(Some(code as i32))
}

fn print_help() {
    println!(
        "mw [--notes <text>]      record a whole shell session until you exit\n\
         mw --shell pwsh|powershell|cmd|<path>  Windows: the shell to record (default: the one you ran mw from)\n\
         mw --live [--notes <text>]  autosave the session to SQLite while it is still running\n\
         mw --version | -V          print the current MemoryWhale version\n\
         mw list [--project X] [--machine Y] [--since 7d]  list recorded sessions\n\
         mw recap [--json|--markdown] [--yesterday|--week] [--project NAME]  summarize terminal and agent activity (default today)\n\
         mw health [--json]       review aging, duplicate and conflicting memories\n\
         mw onboard [--json]      detect agent clients and suggest setup commands\n\
         mw prompt [--examples] [--learn] <text... | ->  polish text and save terms for practice\n\
         mw prompt --lookup <query> | --practice [query]  look up or practice vocabulary locally\n\
         mw preview [tool [JSON]]  inspect an MCP read response locally (default get_context)\n\
         mw timeline --project X [--after DATE] [--before DATE] [--type TYPE] [--limit N]  read-only project event timeline\n\
         mw show <id>             print the full faithful transcript of a session\n\
         mw case create --title T --command-ids 1,2 [--observations X] [--conclusion X] [--unresolved X] [--status open|resolved|closed]\n\
         mw case show|list|export <id>  inspect human-authored case files\n\
         mw recipe save --run 12,19 --description X --criteria X [--cwd DIR]  save a reusable command from verified runs\n\
         mw recipe list | show <id> | copy <id>  browse saved recipes (copy prints the recorded argv JSON, redacted; nothing runs)\n\
         mw mark <text>           bookmark the current debugging moment\n\
         mw remember <text> [ttl:7d] [--force]  save a lesson/conclusion (ttl: auto-expires it; warns on a near-duplicate, --force saves anyway), e.g. \"the fix was passing --features vendored-ssl\"\n\
         mw memory publish        write this repository's lessons to .memorywhale/lessons.md, to commit\n\
         mw memory adopt          read .memorywhale/lessons.md into your review queue\n\
         mw memory suggest        draft a lesson for each error that came back on three or more days\n\
         mw memory pending        list agent-written lessons waiting for review\n\
         mw memory approve|reject <id>  approve a pending lesson, or delete it\n\
         mw memory evidence [<id>] [--json]  what was observed about each lesson: feedback, quotes, outcomes, deliveries\n\
         mw memory stale <id>     retire an outdated lesson without deleting its evidence\n\
         mw memory supersede <old-id> <new-id>  replace an old lesson with a newer one\n\
         mw memory compact [--apply]  preview/apply conservative evidence compaction\n\
         mw knowledge import [--dry-run] [--checkpoint] [PATH...]  propose statements from your Claude Code, Codex, Waku, ChatGPT, and Claude conversations; no PATH finds them all\n\
         mw knowledge pending|approve|keep|reject  review proposed statements (approve: agents may see it; keep: private)\n\
         mw knowledge add|list|search|export|rm|doctor  manage approved statements and write a context pack\n\
         mw playbook [--repo DIR] [--limit N] [--max-chars N] [--explain|--json|--into FILE]  print this repository's lessons as a short block for an agent to read before it starts, or keep that block current in a file such as AGENTS.md\n\
         mw rm [session|command] <id>  delete a saved item and its transcript\n\
         mw prune [--min-bytes N] [--dry-run]  delete empty auto-recorded sessions (noise cleanup)\n\
         mw prune --older-than <7d|24h|2w> [--dry-run]  delete sessions and command runs older than a window\n\
         mw audit                 report capture policy, retained volume, and high-volume sources\n\
         mw retention report       report retained data and future purge targets (read-only)\n\
         mw status                print the effective capture mode for this directory and why\n\
         mw share [session|command] <id> [-o file]  write a self-contained HTML page to send to someone\n\
         mw handoff --ids c:ID,s:ID [--format markdown|json] --output FILE  export an explicit local debugging handoff\n\
         mw discard               inside a recording: throw the current session away — nothing saved\n\
         mw replay <run-id>       rerun a saved command from command_runs\n         mw compare <run-id> <run-id>  compare two command runs field by field (descriptive only)\n\
         mw demo                  seed a small demo terminal-memory dataset\n\
         mw export [project:name] export memory to Markdown + JSON\n\
         mw import <bundle|sqlite> [--checkpoint] merge exported memory (checkpoint also works with shell history)\n\
         mw import --shell-history [FILE] [--limit N]  add your shell history (commands and times only) so a new store has something to search\n\
         mw push <ssh-host> [project:NAME] [--dry-run]  send this machine's memory to a teammate (scp + remote mw import)\n\
         mw pull <ssh-host> [path|project:NAME] copy another machine's memory here and merge it (remote snapshot + scp + import)\n\
         mw checkpoint <action>   create, list, inspect, verify, compare, restore or delete local database copies\n\
         mw snapshot <file> [project:NAME]  write a clean copy of this machine's store, safe to take while it is in use\n\
         mw search <text> [--mode evidence|lessons|recipes|failures] [--explain] [tag:X] [source:command|session|note|document|conversation] [agent:claude|rho|cursor|codewhale|codex|gemini|pi|kiro|terminal] [after:YYYY-MM-DD] [before:YYYY-MM-DD] [limit:N] [--project X] [--machine Y] [--since 7d]  rank memories by relevance (--explain shows why)\n\
         mw search --on <ssh-host> <text>  run the search on another machine over SSH and show its results; nothing is copied\n\
         mw contradictions <a> <b>  flag two memories that share terms but differ on a negation cue (heuristic; stored as pending)\n\
         mw contradictions list | confirm <flag-id> | reject <flag-id>  review stored contradiction flags (memories are never changed)\n\
         mw explain <id> [query]  show the per-signal score breakdown for one memory (ids come from `mw search`)\n\
         mw link <a> <b> [rel:<type>]  link two memories (default relation \"related\"); ids come from `mw search`\n\
         mw unlink <a> <b> [rel:<type>]  remove the link between two memories\n\
         mw links <id>            show a memory's linked neighbors (both directions)\n\
         mw feedback add <memory-id> helpful|irrelevant|outdated|contradicted [--actor NAME]  record local retrieval feedback\n\
         mw feedback list [memory-id] | show <id> | undo <id>  review or reverse feedback\n\
         mw pet [--watch]         a whale whose mood reflects your memory store (--watch animates it)\n\
         mw tui                   interactive terminal browser: type to search, arrow keys to move, Enter to reveal the command\n\
         mw sync-mempalace [--wing NAME] [--limit N] [--dry-run]  sync local memories into a running MemPalace server, idempotent by memory id (needs mempalace_command in config)\n\
         mw git-fix [id]          diagnose the last failed git command (or one by id): what happened, the fix, seen before?\n\
         mw context --github-pr <owner/repo#number[@head-sha]>  hand off one local PR snapshot offline\n\
         mw context [project:name] [--last-error] [--limit N]  print a compact digest to paste into an AI agent\n\
         mw agent [session-id]    export a full session as agent-ready text to paste later (default: latest)\n\
         mw ask [question] [--chat chatgpt|claude|gemini|URL] [--session] [--no-open] [--preview]  package the last failure for your chat AI\n\
         mw doctor [--json]       check the install, shell hooks, MCP server, and Claude/Rho integrations\n\
         mw recall [--limit N]    every note and warning shown to an agent, what it said, and what happened next\n\
         mw global on|off|status  auto-record every new terminal by wiring a shell startup hook (Windows: always-on PowerShell capture)\n\
         mw hooks install|uninstall|status [bash|zsh|fish|pwsh|powershell|cmd]  always-on lightweight capture: command, cwd, exit code, duration (no output); cmd needs Clink\n\
         mw integrate claude [--revert]  install or remove Claude Code hook, skill, and MCP\n\
         mw integrate rho [--revert] [--http [url]] [--token secret]  Rho hook, skill, and MCP (stdio by default; --http for mw-serve /mcp)\n\
         mw integrate codex|cursor|gemini [--config <file>] [--dry-run|--check|--revert]  configure local MCP memory access\n\
         mw integrate cursor --capture [--hooks-file <file>] [--dry-run|--check|--revert]  opt-in local Shell capture only\n\
         mw integrate codex --capture [--hooks-file <file>] [--dry-run|--check|--revert]  opt-in local Bash capture only\n\
         mw integrate gemini --capture [--hooks-file <file>] [--dry-run|--check|--revert]  opt-in local shell capture only\n\
         mw integrate pi [--capture] [--config <file>] [--dry-run|--check|--revert]  configure Pi MCP memory access (--capture also installs the extension)\n\
         mw integrate <rho|codex|cursor> --skill <SKILL.md> [--skills-dir <dir>] [--revert|--check|--dry-run]  optional local skill only\n\
         mw integrate hermes       register mw-mcp in Hermes Agent's config\n\
         mw integrate delphin      check Delphin and print the command that records its turns here\n\
         mw hint <error line>      one line: seen this before, and what fixed it (used by Delphin)\n\
         mw turns --session <id> [--cwd <dir>]  record JSON-line conversation turns from stdin\n         mw github context <pr>  fetch bounded, redacted GitHub PR context through your `gh` login\n\
         mw github import-pr <pr> [--metadata-only]  save PR metadata and CI/review outcomes locally\n\
         mw github compare <before-ref> <after-ref>  compare saved CI outcomes offline\n\
         mw github delete <owner/repo#number[@sha]> --yes  delete one imported local revision\n\
         mw github search <text>  search imported PR snapshots offline\n\
         \n\
         Records every command + output, stored locally and never uploaded.\n\
         Raw transcript: <data_local>/MemoryWhale/sessions/\n\
         Metadata + cleaned transcript: <data_local>/MemoryWhale/memorywhale.sqlite3 (sessions table)"
    );
}

const INTEGRATE_USAGE: &str =
    "usage: mw integrate claude|rho|codex|cursor|gemini|pi|hermes|delphin (see mw --help)";

fn integrate_cmd(args: &[String]) -> Result<(), String> {
    if args.first().map(String::as_str) == Some("pi") {
        return memorywhale_cli::integrate::pi::cli(&args[1..]);
    }
    let capture_client = args
        .first()
        .filter(|client| matches!(client.as_str(), "cursor" | "codex" | "gemini"));
    if let Some(client) = capture_client.filter(|_| args.iter().any(|arg| arg == "--capture")) {
        if args.iter().filter(|arg| *arg == "--capture").count() != 1
            || args.iter().any(|arg| arg == "--skill")
        {
            return Err(
                "--capture must be supplied once and cannot be combined with --skill".into(),
            );
        }
        let options = args[1..]
            .iter()
            .filter(|arg| *arg != "--capture")
            .cloned()
            .collect::<Vec<_>>();
        return match client.as_str() {
            "codex" => memorywhale_cli::integrate::hook_capture::codex_cli(&options),
            "gemini" => memorywhale_cli::integrate::hook_capture::gemini_cli(&options),
            _ => memorywhale_cli::integrate::hook_capture::cli(&options),
        };
    }
    if args.iter().any(|arg| arg == "--skill") {
        return memorywhale_cli::integrate::portable::cli(args);
    }
    match args.first().map(String::as_str) {
        Some("codex" | "cursor" | "gemini") => memorywhale_cli::integrate::mcp_client::cli(args),
        Some("claude" | "claude-code") => memorywhale_cli::integrate::claude::cli(&args[1..]),
        Some("rho") => memorywhale_cli::integrate::rho::cli(&args[1..]),
        Some("delphin") if args.len() == 1 => integrate_delphin(),
        Some("hermes") if args.len() == 1 => {
            let config_path = memorywhale_cli::integrate::hermes::install()?;
            println!(
                "MemoryWhale added to Hermes Agent in {}",
                config_path.display()
            );
            Ok(())
        }
        Some(other) => Err(format!(
            "unsupported integration {other:?}; {INTEGRATE_USAGE}"
        )),
        None => Err(INTEGRATE_USAGE.to_string()),
    }
}

/// Shown only on a genuine cold start: no hook wired and nothing recorded yet.
/// Explains `mw` and offers to enable auto-recording; on "no" it falls through
/// to recording this one session so bare `mw` still works as documented.
/// On native Windows it offers always-on PowerShell capture instead; on "no"
/// it likewise records this one session (through ConPTY).
fn first_run_welcome() -> Result<(), String> {
    use std::io::{IsTerminal, Write};

    let sessions = global_capture() == GlobalCapture::Sessions;
    // Existing user or scripted call → behave exactly as before (record).
    let already_on = if sessions {
        global_enabled_path().map(|p| p.exists()).unwrap_or(false)
    } else {
        global_enabled_and_wired() == (true, true)
    };
    if already_on {
        return Ok(());
    }
    if !std::io::stdin().is_terminal() {
        return Ok(());
    }
    // Windows records commands, never sessions, so any command counts there.
    let count_sql = if sessions {
        "SELECT COUNT(*) FROM sessions"
    } else {
        "SELECT (SELECT COUNT(*) FROM sessions) + (SELECT COUNT(*) FROM command_runs)"
    };
    let recorded_before = open_session_db()
        .and_then(|conn| {
            conn.query_row(count_sql, [], |row| row.get::<_, i64>(0))
                .map_err(|err| err.to_string())
        })
        .map(|count| count > 0)
        .unwrap_or(false);
    if recorded_before {
        return Ok(());
    }

    let setup = if sessions {
        "The easiest way to use it is to auto-record every new terminal — no\n\
         need to type `mw` each time. This adds one line to your shell startup\n\
         file (`mw global off` undoes it).\n"
    } else {
        "The easiest way to use it on Windows is always-on capture in PowerShell:\n\
         every command, its folder, exit code and duration, with nothing to type\n\
         first. This adds one block to your PowerShell profile (Windows PowerShell,\n\
         and PowerShell 7 if installed); `mw global off` undoes it.\n"
    };
    println!(
        "🐬 Welcome to MemoryWhale.\n\
         \n\
         It records your terminal commands, output, and errors into a local\n\
         SQLite database so debugging context survives crashes, SSH drops, and\n\
         switching machines. Nothing is ever uploaded.\n\
         \n\
         {setup}"
    );
    let ask = |question: &str| -> Result<bool, String> {
        print!("{question} [y/N] ");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        std::io::stdin()
            .read_line(&mut answer)
            .map_err(|err| format!("failed to read input: {err}"))?;
        Ok(matches!(answer.trim(), "y" | "Y" | "yes" | "Yes"))
    };
    // An empty store has nothing to search; the shell's own history fills it.
    if let Some(history) = default_shell_history() {
        println!(
            "Your shell history ({}) can go in first, so there is something to\n\
             search right away: commands and times only, secrets masked.\n",
            history.display()
        );
        if ask("Import your shell history now?")? {
            if let Err(err) = import_shell_history(&history, 5000) {
                eprintln!("mw: {err}");
            }
        }
        println!();
    }
    let question = if sessions {
        "Enable auto-recording in every new terminal now?"
    } else {
        "Turn on always-on capture in PowerShell now?"
    };
    if ask(question)? {
        global_on()?;
        std::process::exit(0);
    }

    println!("\nNo problem — recording just this one session. Type `exit` to stop.");
    println!("Run `mw --help` to see everything, or `mw global on` later.\n");
    Ok(())
}

struct SessionDraft<'a> {
    shell: &'a str,
    cwd: Option<&'a str>,
    repository: Option<&'a memorywhale_cli::repository::RepositoryIdentity>,
    transcript_path: &'a str,
    notes: &'a str,
    started_at: &'a str,
    /// False under `commands-only`: session metadata is kept, the transcript
    /// (and its on-disk path) never reaches the database.
    store_output: bool,
}

/// `capture = "off"` for this directory: hand the user a plain interactive
/// shell. `mw` is often `exec`d by the global hook, so it must still leave a
/// usable shell behind — it just records nothing, anywhere.
fn run_unrecorded_shell(shell: &str, source: &str) -> Result<(), String> {
    eprintln!("mw: capture is OFF for this directory ({source}) — nothing will be recorded.");
    let mut command = Command::new(shell);
    #[cfg(windows)]
    command.args(memorywhale_cli::conpty::shell_args(shell));
    command
        .env("MW_RECORDING", "1")
        .status()
        .map_err(|err| format!("failed to launch {shell}: {err}"))?;
    Ok(())
}

impl SessionDraft<'_> {
    /// Under `commands-only` the scratch transcript is deleted on exit, so the
    /// database must not point at it.
    fn stored_transcript_path(&self) -> &str {
        if self.store_output {
            self.transcript_path
        } else {
            ""
        }
    }
}

struct LiveSync {
    stop: Arc<AtomicBool>,
    handle: thread::JoinHandle<()>,
}

fn insert_live_session(draft: &SessionDraft<'_>) -> Result<i64, String> {
    let conn = open_session_db()?;
    let stored_notes = memorywhale_cli::sanitize_capture(draft.notes);
    conn.execute(
        "
        INSERT INTO sessions
            (shell, cwd, transcript_path, transcript, notes, started_at, ended_at, byte_count,
             status, project, machine, repository_id, repository_name, worktree_root)
        VALUES (?1, ?2, ?3, '', ?4, ?5, ?5, 0, 'recording', ?6, ?7, ?8, ?9, ?10)
        ",
        params![
            draft.shell,
            draft.cwd,
            draft.stored_transcript_path(),
            stored_notes,
            draft.started_at,
            memorywhale_cli::project_of(&stored_notes),
            memorywhale_cli::machine_name(),
            draft.repository.map(|repo| repo.id.as_str()),
            draft.repository.map(|repo| repo.name.as_str()),
            draft.repository.map(|repo| repo.worktree_root.as_str())
        ],
    )
    .map_err(|err| format!("failed to create live session row: {err}"))?;
    Ok(conn.last_insert_rowid())
}

fn insert_finished_session(
    draft: &SessionDraft<'_>,
    transcript_path: &PathBuf,
    ended_at: &str,
) -> Result<(i64, i64), String> {
    let raw =
        fs::read(transcript_path).map_err(|err| format!("failed to read transcript: {err}"))?;
    let byte_count = raw.len() as i64;
    let cleaned = if draft.store_output {
        clean_transcript(&String::from_utf8_lossy(&raw))
    } else {
        String::new()
    };
    let stored_notes = memorywhale_cli::sanitize_capture(draft.notes);
    let conn = open_session_db()?;
    conn.execute(
        "
        INSERT INTO sessions
            (shell, cwd, transcript_path, transcript, notes, started_at, ended_at, byte_count,
             status, project, machine, repository_id, repository_name, worktree_root)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'finished', ?9, ?10, ?11, ?12, ?13)
        ",
        params![
            draft.shell,
            draft.cwd,
            draft.stored_transcript_path(),
            cleaned,
            stored_notes,
            draft.started_at,
            ended_at,
            byte_count,
            memorywhale_cli::project_of(&stored_notes),
            memorywhale_cli::machine_name(),
            draft.repository.map(|repo| repo.id.as_str()),
            draft.repository.map(|repo| repo.name.as_str()),
            draft.repository.map(|repo| repo.worktree_root.as_str())
        ],
    )
    .map_err(|err| format!("failed to insert session: {err}"))?;
    Ok((conn.last_insert_rowid(), byte_count))
}

/// Delete a saved session (default) or command run by id, including a session's
/// transcript file so the dashboard can't re-recover it.
fn rm_memory(args: &[String]) -> Result<(), String> {
    let (kind, id): (&str, i64) = match args {
        [k, id] if k == "session" || k == "command" => (
            k.as_str(),
            id.parse().map_err(|_| format!("invalid id {id:?}"))?,
        ),
        [id] => (
            "session",
            id.parse().map_err(|_| format!("invalid id {id:?}"))?,
        ),
        _ => return Err("usage: mw rm [session|command] <id>".to_string()),
    };
    let conn = open_session_db()?;
    if kind == "session" {
        match conn.query_row(
            "SELECT transcript_path FROM sessions WHERE id = ?1",
            params![id],
            |r| r.get::<_, Option<String>>(0),
        ) {
            Ok(path) => {
                if let Some(p) = path {
                    let _ = fs::remove_file(&p);
                }
                conn.execute("DELETE FROM sessions WHERE id = ?1", params![id])
                    .map_err(|e| format!("failed to delete session: {e}"))?;
                println!("mw: removed session #{id} (and its transcript).");
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => return Err(format!("no session #{id}")),
            Err(e) => return Err(format!("failed to look up session: {e}")),
        }
    } else {
        match conn.query_row(
            "SELECT 1 FROM command_runs WHERE id = ?1",
            params![id],
            |_| Ok(()),
        ) {
            Ok(()) => {
                let linked: bool = conn
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM case_file_commands WHERE command_run_id = ?1)",
                        params![id],
                        |r| r.get(0),
                    )
                    .map_err(|e| format!("failed to check case links: {e}"))?;
                if linked {
                    return Err(format!(
                        "cannot delete command run #{id}: it is linked to a case file"
                    ));
                }
                let tx = conn
                    .unchecked_transaction()
                    .map_err(|e| format!("failed to start delete transaction: {e}"))?;
                tx.execute(
                    "DELETE FROM command_arguments WHERE command_run_id = ?1",
                    params![id],
                )
                .map_err(|e| format!("failed to delete command arguments: {e}"))?;
                tx.execute("DELETE FROM command_runs WHERE id = ?1", params![id])
                    .map_err(|e| format!("failed to delete command run: {e}"))?;
                tx.commit()
                    .map_err(|e| format!("failed to commit command-run delete: {e}"))?;
                println!("mw: removed command run #{id}.");
            }
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                return Err(format!("no command run #{id}"))
            }
            Err(e) => return Err(format!("failed to look up command run: {e}")),
        }
    }
    Ok(())
}

/// Summarize what is retained so users can spot unexpectedly sensitive or
/// high-volume capture before deciding what to prune or remove.
fn audit_cmd() -> Result<(), String> {
    let cwd =
        env::current_dir().map_err(|e| format!("failed to resolve current directory: {e}"))?;
    let rule = memorywhale_cli::capture_rule(&cwd);
    let db_path = database_path()?;
    let conn = open_session_db()?;
    let db_bytes = fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0);
    let sessions: (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(byte_count), 0) FROM sessions",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| format!("failed to audit sessions: {e}"))?;
    let commands: (i64, i64) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(length(stdout) + length(stderr)), 0) FROM command_runs",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(|e| format!("failed to audit command runs: {e}"))?;

    println!("MemoryWhale privacy audit");
    println!("  current directory: {}", cwd.display());
    println!("  capture mode: {} ({})", rule.mode.as_str(), rule.source);
    println!(
        "  per-field limit: {} bytes (MEMORYWHALE_MAX_CAPTURE_BYTES)",
        memorywhale_cli::max_capture_bytes()
    );
    println!("  database: {} ({} bytes)", db_path.display(), db_bytes);
    println!("  sessions: {} ({} raw bytes)", sessions.0, sessions.1);
    println!(
        "  command runs: {} ({} stored output bytes)",
        commands.0, commands.1
    );

    println!("\nHighest-volume session sources:");
    let mut stmt = conn
        .prepare(
            "SELECT COALESCE(NULLIF(cwd, ''), '(unknown)'), COUNT(*), COALESCE(SUM(byte_count), 0)
             FROM sessions GROUP BY cwd ORDER BY 3 DESC LIMIT 10",
        )
        .map_err(|e| format!("failed to group session sources: {e}"))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|e| format!("failed to read session sources: {e}"))?;
    let mut found = false;
    for row in rows {
        let (source, count, bytes) = row.map_err(|e| format!("failed to read audit row: {e}"))?;
        println!("  {bytes:>10} bytes  {count:>5} sessions  {source}");
        found = true;
    }
    if !found {
        println!("  no session captures");
    }

    println!("\nCleanup: `mw rm <id>` deletes one session and transcript; use");
    println!("`mw prune --older-than 30d --dry-run` to preview retention cleanup.");
    Ok(())
}

/// Run inside a recorded shell to throw the current session away. Drops a marker
/// file next to the transcript; the parent `mw` sees it on exit and saves nothing.
fn discard_cmd() -> Result<(), String> {
    let path = env::var("MW_TRANSCRIPT").map_err(|_| {
        "mw discard only works inside a recorded session (started by `mw` or auto-record)."
            .to_string()
    })?;
    fs::write(format!("{path}.discarded"), b"1")
        .map_err(|e| format!("failed to mark session for discard: {e}"))?;
    println!("mw: this session will NOT be saved. Type {EXIT_HINT} to close the shell.");
    Ok(())
}

fn retention_cmd(args: &[String]) -> Result<(), String> {
    if args.first().map(String::as_str) != Some("report") || args.len() > 1 {
        return Err("usage: mw retention report (read-only; no data is deleted)".to_string());
    }
    let conn = open_session_db()?;
    let report = memorywhale_cli::retention_report(&conn)?;
    println!("MemoryWhale retention report (DRY RUN — no data changed)");
    println!("\nCounts and time range");
    println!(
        "  sessions: {} ({} bytes; oldest {}; newest {})",
        report.sessions,
        report.session_bytes,
        report.oldest_session.as_deref().unwrap_or("none"),
        report.newest_session.as_deref().unwrap_or("none")
    );
    println!(
        "  command runs: {} ({} bytes of stdout/stderr; oldest {}; newest {})",
        report.runs,
        report.output_bytes,
        report.oldest_run.as_deref().unwrap_or("none"),
        report.newest_run.as_deref().unwrap_or("none")
    );
    println!(
        "  screenshots: {} | bookmarks: {} | pending agent notes: {}",
        report.screenshots, report.bookmarks, report.pending_notes
    );
    println!("\nLargest outputs (command runs)");
    for (id, size, command) in &report.largest_outputs {
        println!("  #{id}: {size} bytes — {command}");
    }
    println!("\nProject breakdown");
    for (name, count) in &report.projects {
        println!("  {name}: {count}");
    }
    println!("Agent breakdown");
    for (name, count) in &report.agents {
        println!("  {name}: {count}");
    }
    println!("\nFuture purge targets (not selected or deleted): sessions/transcripts, command outputs, screenshots/files, and bookmarks; narrow selectors and explicit confirmation would be required.");
    Ok(())
}

/// Delete empty/near-empty auto-recorded sessions — the noise left by opening a
/// terminal and closing it without doing anything. Only touches `interrupted`
/// sessions below the byte threshold; deliberate `finished` sessions are safe.
fn prune_cmd(args: &[String]) -> Result<(), String> {
    let mut min_bytes: i64 = 200;
    let mut dry = false;
    let mut iter = args.iter();
    while let Some(a) = iter.next() {
        match a.as_str() {
            "--min-bytes" => {
                min_bytes = iter
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| "--min-bytes needs a number".to_string())?;
            }
            "--dry-run" => dry = true,
            "--older-than" => {
                let spec = iter
                    .next()
                    .ok_or_else(|| "--older-than needs a duration, e.g. 30d".to_string())?;
                return prune_older_than(spec, dry || args.iter().any(|a| a == "--dry-run"));
            }
            other => {
                return Err(format!(
                    "unexpected argument {other:?}; usage: mw prune [--min-bytes N] [--older-than 30d] [--dry-run]"
                ))
            }
        }
    }
    let conn = open_session_db()?;
    let mut stmt = conn
        .prepare(
            "SELECT id, transcript_path FROM sessions
             WHERE status = 'interrupted' AND byte_count < ?1",
        )
        .map_err(|err| format!("failed to query sessions: {err}"))?;
    let targets: Vec<(i64, Option<String>)> = stmt
        .query_map(params![min_bytes], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|err| format!("query error: {err}"))?
        .filter_map(Result::ok)
        .collect();

    if targets.is_empty() {
        println!("mw: nothing to prune (no interrupted sessions under {min_bytes} bytes).");
        return Ok(());
    }
    if dry {
        println!(
            "mw: would remove {} interrupted session(s) under {min_bytes} bytes (dry run).",
            targets.len()
        );
        return Ok(());
    }
    let mut n = 0;
    for (id, transcript_path) in &targets {
        if let Some(p) = transcript_path {
            let _ = fs::remove_file(p);
        }
        let _ = conn.execute("DELETE FROM sessions WHERE id = ?1", params![id]);
        n += 1;
    }
    println!("mw: pruned {n} empty/interrupted session(s) (and their transcripts).");
    Ok(())
}

/// Delete sessions (and their transcripts) and command runs older than a
/// relative window like `30d`. Reuses the `--since` duration parser.
fn prune_older_than(spec: &str, dry: bool) -> Result<(), String> {
    let cutoff = (Utc::now() - memorywhale_cli::parse_since(spec)?).to_rfc3339();
    let conn = open_session_db()?;

    let mut stmt = conn
        .prepare("SELECT id, transcript_path FROM sessions WHERE started_at < ?1")
        .map_err(|err| format!("failed to query sessions: {err}"))?;
    let sessions: Vec<(i64, Option<String>)> = stmt
        .query_map(params![cutoff], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|err| format!("query error: {err}"))?
        .filter_map(Result::ok)
        .collect();
    let runs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM command_runs c WHERE c.created_at < ?1 AND NOT EXISTS (SELECT 1 FROM case_file_commands x WHERE x.command_run_id = c.id)",
            params![cutoff],
            |r| r.get(0),
        )
        .unwrap_or(0);

    if sessions.is_empty() && runs == 0 {
        println!("mw: nothing older than {spec}.");
        return Ok(());
    }
    if dry {
        println!(
            "mw: would remove {} session(s) and {runs} command run(s) older than {spec} (dry run).",
            sessions.len()
        );
        for (id, path) in &sessions {
            println!(
                "  session #{id}{}",
                path.as_deref()
                    .map(|p| format!(" -> {p}"))
                    .unwrap_or_default()
            );
        }
        return Ok(());
    }
    // Recipes keep their own payload; deleting a source run only drops its
    // provenance link (ON DELETE CASCADE on command_recipe_sources).
    let tx = conn
        .unchecked_transaction()
        .map_err(|e| format!("failed to begin prune: {e}"))?;
    for (id, _) in &sessions {
        tx.execute("DELETE FROM sessions WHERE id = ?1", params![id])
            .map_err(|e| format!("failed to delete session: {e}"))?;
    }
    // Case-linked runs are retained evidence; prune skips them.
    let deleted_runs = prune_command_runs(&tx, &cutoff)?;
    tx.commit()
        .map_err(|e| format!("failed to commit prune: {e}"))?;
    // Only remove transcripts once their rows are gone for good.
    for (_, transcript_path) in &sessions {
        if let Some(p) = transcript_path.as_deref().filter(|p| !p.is_empty()) {
            if let Err(e) = fs::remove_file(p) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    eprintln!("mw: failed to remove transcript {p}: {e}");
                }
            }
        }
    }
    println!(
        "mw: pruned {} session(s) and {} command run(s) older than {spec}.",
        sessions.len(),
        deleted_runs
    );
    Ok(())
}

/// Delete unlinked command runs older than `cutoff` in one statement, so it is
/// atomic. Their `command_arguments` go with them via `ON DELETE CASCADE`;
/// case-linked runs are skipped, so the `ON DELETE RESTRICT` link never fires.
fn prune_command_runs(conn: &Connection, cutoff: &str) -> Result<usize, String> {
    conn.execute(
        "DELETE FROM command_runs WHERE created_at < ?1 AND NOT EXISTS (SELECT 1 FROM case_file_commands x WHERE x.command_run_id = command_runs.id)",
        params![cutoff],
    )
    .map_err(|e| format!("failed to prune command runs: {e}"))
}

/// Locate a sibling MemoryWhale binary (installed next to this one), falling
/// back to the bare name on PATH.
fn sibling_binary(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(name)))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from(name))
}

/// Write a self-contained, redacted HTML page for one session or command run,
/// to hand to a teammate. Reuses `mw-view`'s renderer.
fn share_cmd(args: &[String]) -> Result<(), String> {
    let mut kind: Option<&str> = None;
    let mut id: Option<String> = None;
    let mut output: Option<String> = None;
    let mut iter = args.iter();
    while let Some(a) = iter.next() {
        match a.as_str() {
            "session" | "command" => {
                kind = Some(if a == "session" { "session" } else { "command" })
            }
            "-o" | "--output" => {
                output = Some(
                    iter.next()
                        .cloned()
                        .ok_or_else(|| "-o needs a file path".to_string())?,
                )
            }
            other if other.starts_with('-') => {
                return Err(format!(
                    "unknown option {other:?}; usage: mw share <id> [-o file.html]"
                ))
            }
            other => id = Some(other.to_string()),
        }
    }
    let id =
        id.ok_or_else(|| "usage: mw share [session|command] <id> [-o file.html]".to_string())?;
    let output = output.unwrap_or_else(|| format!("memory-{id}.html"));

    let mut cmd = Command::new(sibling_binary("mw-view"));
    if let Some(k) = kind {
        cmd.arg(k);
    }
    cmd.arg(&id).arg("--no-open").arg("-o").arg(&output);
    let result = cmd
        .output()
        .map_err(|err| format!("failed to run mw-view (is MemoryWhale installed?): {err}"))?;
    if !result.status.success() {
        return Err(format!(
            "could not render #{id}: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    println!("mw: wrote shareable page to {output}");
    println!("    It's self-contained and local — send the file; nothing was uploaded.");
    Ok(())
}

fn start_live_sync(id: i64, transcript_path: PathBuf, store_output: bool) -> LiveSync {
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let handle = thread::spawn(move || {
        while !thread_stop.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_secs(LIVE_SYNC_INTERVAL_SECS));
            if thread_stop.load(Ordering::SeqCst) {
                break;
            }
            let ended_at = Utc::now().to_rfc3339();
            let _ = update_session_from_transcript(
                id,
                &transcript_path,
                &ended_at,
                "recording",
                store_output,
            );
        }
    });
    LiveSync { stop, handle }
}

fn update_session_from_transcript(
    id: i64,
    transcript_path: &PathBuf,
    ended_at: &str,
    status: &str,
    store_output: bool,
) -> Result<i64, String> {
    let raw = match fs::read(transcript_path) {
        Ok(raw) => raw,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(err) => return Err(format!("failed to read transcript: {err}")),
    };
    let byte_count = raw.len() as i64;
    let cleaned = if store_output {
        clean_transcript(&String::from_utf8_lossy(&raw))
    } else {
        String::new()
    };
    let conn = open_session_db()?;
    conn.execute(
        "
        UPDATE sessions
        SET transcript = ?1, ended_at = ?2, byte_count = ?3, status = ?4
        WHERE id = ?5
        ",
        params![cleaned, ended_at, byte_count, status, id],
    )
    .map_err(|err| format!("failed to autosave session: {err}"))?;
    Ok(byte_count)
}

fn feedback_cmd(args: &[String]) -> Result<(), String> {
    feedback_on(&open_session_db()?, args)
}

fn feedback_on(conn: &Connection, args: &[String]) -> Result<(), String> {
    let action = args.first().map(String::as_str).unwrap_or("list");
    match action {
        "add" => {
            const USAGE: &str = "usage: mw feedback add <memory-id> <kind> [--actor NAME]";
            let (id_arg, kind, actor) = match &args[1..] {
                [id, kind] => (id, kind.as_str(), None),
                [id, kind, flag, actor] if flag == "--actor" => {
                    (id, kind.as_str(), Some(actor.as_str()))
                }
                _ => return Err(USAGE.into()),
            };
            let memory_id = parse_link_id(id_arg)?;
            if !["helpful", "irrelevant", "outdated", "contradicted"].contains(&kind) {
                return Err(
                    "feedback kind must be helpful, irrelevant, outdated, or contradicted".into(),
                );
            }
            let known = memory_map(conn)?;
            if !known.contains_key(&memory_id) {
                use memorywhale_core::sqlite::{decode_id, Source};
                // Decode known IDs so even i64::MAX input cannot overflow a namespace.
                if let Some(lesson_memory_id) = known
                    .keys()
                    .find(|&&id| decode_id(id) == (Source::Note, memory_id))
                {
                    return Err(format!(
                        "no memory with id {memory_id}; lesson #{memory_id} is memory {lesson_memory_id}"
                    ));
                }
                return Err(format!(
                    "no memory with id {memory_id} (list ids with `mw search`)"
                ));
            }
            conn.execute("INSERT INTO retrieval_feedback (memory_id,kind,created_at,actor) VALUES (?1,?2,?3,?4)", params![memory_id, kind, Utc::now().to_rfc3339(), actor]).map_err(|e| e.to_string())?;
            println!(
                "feedback #{} recorded (display-only)",
                conn.last_insert_rowid()
            );
        }
        "list" | "show" => {
            if args.len() > 2 || (action == "show" && args.len() != 2) {
                return Err(
                    "usage: mw feedback list [memory-id] | mw feedback show <feedback-id>".into(),
                );
            }
            let (sql, id): (&str, Option<i64>) = if action == "show" {
                ("SELECT id,memory_id,kind,created_at,actor,undone_at FROM retrieval_feedback WHERE id=?1", Some(args.get(1).ok_or("feedback id required")?.parse().map_err(|_| "invalid feedback id")?))
            } else {
                ("SELECT id,memory_id,kind,created_at,actor,undone_at FROM retrieval_feedback WHERE (?1 IS NULL OR memory_id=?1) ORDER BY id DESC", args.get(1).map(|x| x.parse().map_err(|_| "invalid memory id")).transpose()?)
            };
            let mut st = conn.prepare(sql).map_err(|e| e.to_string())?;
            let rows = st
                .query_map(params![id], |r| {
                    Ok(format!(
                        "#{} memory={} {} {} actor={} undone={} ",
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                        r.get::<_, Option<String>>(5)?.unwrap_or_default()
                    ))
                })
                .map_err(|e| e.to_string())?;
            let mut printed = 0;
            for row in rows {
                // actor is free-form input: strip terminal controls before printing.
                println!("{}", compare_text(&row.map_err(|e| e.to_string())?));
                printed += 1;
            }
            if action == "show" && printed == 0 {
                return Err(format!("no feedback #{}", args[1]));
            }
        }
        "undo" => {
            let [_, id] = args else {
                return Err("usage: mw feedback undo <feedback-id>".into());
            };
            let id: i64 = id.parse().map_err(|_| "invalid feedback id")?;
            let changed = conn
                .execute(
                    "UPDATE retrieval_feedback SET undone_at=?1 WHERE id=?2 AND undone_at IS NULL",
                    params![Utc::now().to_rfc3339(), id],
                )
                .map_err(|e| e.to_string())?;
            if changed == 0 {
                return Err(format!(
                    "no active feedback #{id} (it does not exist or was already undone)"
                ));
            }
            println!("feedback #{id} undone");
        }
        _ => return Err("usage: mw feedback add|list|show|undo".into()),
    }
    Ok(())
}

fn open_session_db() -> Result<Connection, String> {
    let db_path = database_path()?;
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("failed to create data dir: {err}"))?;
        memorywhale_cli::restrict_path_permissions(parent, true)?;
    }
    let conn = memorywhale_cli::storage::open_path(&db_path)?;
    memorywhale_cli::restrict_path_permissions(&db_path, false)?;
    Ok(conn)
}

fn mark_bookmark(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("usage: mw mark <text>".to_string());
    }
    let label = args.join(" ");
    let cwd = env::current_dir()
        .ok()
        .and_then(|path| path.to_str().map(ToOwned::to_owned));
    let id = memorywhale_cli::remember(&label, cwd.as_deref())?;
    println!("mw: marked bookmark #{id}");
    Ok(())
}

/// Manage reusable, metadata-only command recipes. Recipes are never executed;
/// `copy` prints the recorded command for a human or another tool to inspect.
fn recipe_cmd(args: &[String]) -> Result<(), String> {
    let action = args.first().map(String::as_str).unwrap_or("list");
    let conn = open_session_db()?;
    match action {
        "save" => {
            let mut runs = Vec::new();
            let mut description = None;
            let mut cwd = None;
            let mut criteria = None;
            let mut i = 1;
            while i < args.len() {
                let key = &args[i];
                i += 1;
                let value = args
                    .get(i)
                    .filter(|v| !v.starts_with("--"))
                    .ok_or_else(|| format!("missing value for {key}"))?;
                i += 1;
                let once = |slot: &Option<String>| match slot {
                    Some(_) => Err(format!("{key} given more than once")),
                    None => Ok(Some(value.clone())),
                };
                match key.as_str() {
                    "--run" => runs.extend(
                        value
                            .split(',')
                            .map(|v| {
                                v.parse::<i64>()
                                    .map_err(|_| format!("invalid command run id: {v}"))
                            })
                            .collect::<Result<Vec<_>, _>>()?,
                    ),
                    "--description" => description = once(&description)?,
                    "--cwd" => cwd = once(&cwd)?,
                    "--criteria" => criteria = once(&criteria)?,
                    _ => return Err(format!("unknown option {key}")),
                }
            }
            // Stored text is redacted like other captured text, so secrets in
            // it cannot leave the machine through `mw export`.
            let clean = memorywhale_cli::case_files::clean;
            let description = description
                .filter(|v| !v.is_empty())
                .map(|v| clean(&v))
                .ok_or("--description is required")?;
            let criteria = criteria
                .filter(|v| !v.is_empty())
                .map(|v| clean(&v))
                .ok_or("--criteria is required")?;
            let cwd = cwd.filter(|v| !v.is_empty()).map(|v| clean(&v));
            if runs.is_empty() {
                return Err("at least one explicit --run ID is required".into());
            }
            let tx = conn
                .unchecked_transaction()
                .map_err(|e| format!("failed to begin recipe save: {e}"))?;
            let mut stmt = tx
                .prepare("SELECT command, argv_json, cwd FROM command_runs WHERE id = ?1")
                .map_err(|e| format!("failed to read command runs: {e}"))?;
            let mut rows = Vec::new();
            let mut seen = std::collections::HashSet::new();
            runs.retain(|id| seen.insert(*id));
            for id in &runs {
                rows.push(
                    stmt.query_row([id], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, Option<String>>(2)?,
                        ))
                    })
                    .map_err(|_| format!("recorded command run not found: {id}"))?,
                );
            }
            let (command, argv, recorded_cwd) = &rows[0];
            if rows
                .iter()
                .skip(1)
                .any(|(c, a, _)| c != command || a != argv)
            {
                return Err("source runs have incompatible command payloads".into());
            }
            let cwd = cwd.or_else(|| recorded_cwd.as_deref().map(clean));
            // Clean each recorded argument, then re-encode, so the stored payload
            // stays valid JSON and carries no secret the run's argv held.
            let argv: Vec<String> = serde_json::from_str(argv)
                .map_err(|e| format!("recorded argv is not valid JSON: {e}"))?;
            let argv = serde_json::to_string(&argv.iter().map(|a| clean(a)).collect::<Vec<_>>())
                .map_err(|e| format!("failed to encode recipe arguments: {e}"))?;
            drop(stmt);
            tx.execute("INSERT INTO command_recipes (description,cwd,args_json,expected_criteria,created_at) VALUES (?1,?2,?3,?4,?5)", params![description,cwd,argv,criteria,Utc::now().to_rfc3339()]).map_err(|e| format!("failed to save recipe: {e}"))?;
            let recipe_id = tx.last_insert_rowid();
            for (position, id) in runs.iter().enumerate() {
                tx.execute("INSERT INTO command_recipe_sources (recipe_id,command_run_id,position) VALUES (?1,?2,?3)", params![recipe_id,id,position as i64]).map_err(|e| format!("failed to save recipe source: {e}"))?;
            }
            tx.commit()
                .map_err(|e| format!("failed to commit recipe save: {e}"))?;
            println!(
                "saved recipe #{recipe_id}: {} ({})",
                compare_text(&description),
                compare_text(command)
            );
            Ok(())
        }
        "list" => {
            if args.len() > 1 {
                return Err("usage: mw recipe list".into());
            }
            let mut s = conn.prepare("SELECT id,description,cwd,expected_criteria FROM command_recipes ORDER BY id DESC").map_err(|e| e.to_string())?;
            let rows = s
                .query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            for r in rows {
                let (id, d, c, k) = r.map_err(|e| e.to_string())?;
                println!(
                    "#{id} {} cwd={} criteria={}",
                    compare_text(&d),
                    compare_text(&c.unwrap_or_default()),
                    compare_text(&k)
                );
            }
            Ok(())
        }
        "show" | "copy" => {
            if args.len() != 2 {
                return Err("usage: mw recipe show|copy <recipe-id>".into());
            }
            let id: i64 = args
                .get(1)
                .ok_or("usage: mw recipe show|copy <recipe-id>")?
                .parse()
                .map_err(|_| "invalid recipe id")?;
            let row=conn.query_row("SELECT description,cwd,args_json,expected_criteria FROM command_recipes WHERE id=?1",[id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,Option<String>>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?))).map_err(|_| format!("recipe not found: {id}"))?;
            let sources:Vec<i64>=conn.prepare("SELECT command_run_id FROM command_recipe_sources WHERE recipe_id=?1 ORDER BY position").map_err(|e| e.to_string())?.query_map([id],|r|r.get(0)).map_err(|e| e.to_string())?.collect::<Result<_,_>>().map_err(|e|e.to_string())?;
            if action == "copy" {
                // Full document, no truncation: the stored JSON is already
                // redacted, and clean() only strips controls/re-redacts.
                println!("{}", memorywhale_cli::case_files::clean(&row.2));
            } else {
                println!("recipe #{id}: {}\ncwd: {}\nargs: {}\nexpected: {}\nsource runs: {:?}\n(no execution performed)",compare_text(&row.0),compare_text(&row.1.unwrap_or_default()),compare_text(&row.2),compare_text(&row.3),sources);
            }
            Ok(())
        }
        _ => Err("usage: mw recipe save|list|show|copy".into()),
    }
}

/// Save a freeform lesson/conclusion (not tied to a specific command), so you
/// or an agent can search it back out later with `mw search`/`mw context` or
/// the MCP `search_memory` tool. Shares storage with `mw mark`.
fn memory_lifecycle_cmd(args: &[String]) -> Result<(), String> {
    let conn = open_session_db()?;
    match args {
        [action, rest @ ..] if action == "evidence" => {
            return memory_evidence_cmd(&conn, rest);
        }
        [action, id] if action == "stale" => {
            let id = id
                .parse()
                .map_err(|_| format!("invalid memory id {id:?}"))?;
            memorywhale_cli::mark_note_stale(&conn, id)?;
            println!("mw: memory #{id} marked stale; its evidence was preserved.");
        }
        [action, old_id, new_id] if action == "supersede" => {
            let old_id = old_id
                .parse()
                .map_err(|_| format!("invalid memory id {old_id:?}"))?;
            let new_id = new_id
                .parse()
                .map_err(|_| format!("invalid memory id {new_id:?}"))?;
            memorywhale_cli::supersede_note(&conn, old_id, new_id)?;
            println!("mw: memory #{old_id} superseded by #{new_id}; both records were preserved.");
        }
        [action, rest @ ..] if action == "compact" => {
            return memory_compact_cmd(&conn, rest);
        }
        [action] if action == "publish" || action == "adopt" => {
            let cwd = env::current_dir().map_err(|e| format!("no current directory: {e}"))?;
            let repo = memorywhale_cli::repository::discover(&cwd.to_string_lossy())
                .ok_or("not inside a git repository")?;
            if action == "publish" {
                let (path, added) =
                    memorywhale_cli::publish_repo_lessons(&conn, &repo.worktree_root)?;
                if added == 0 {
                    println!("mw: no new lessons for this repository.");
                } else {
                    println!(
                        "mw: wrote {added} lesson(s) to {}. Read it, then commit it to share.",
                        path.display()
                    );
                }
            } else {
                let added = memorywhale_cli::adopt_repo_lessons(&conn, &repo.worktree_root)?;
                println!(
                    "mw: {added} new lesson(s) from {} are waiting for review; run `mw memory pending`.",
                    memorywhale_cli::REPO_LESSONS_FILE
                );
            }
        }
        [action] if action == "suggest" => {
            let drafts = memorywhale_cli::draft_recurring_lessons(&conn)?;
            if drafts.is_empty() {
                println!(
                    "mw: no error has come back on three or more days without a lesson or an earlier draft."
                );
            }
            for draft in &drafts {
                println!("#{}  {}", draft.id, memorywhale_cli::redact(&draft.label));
            }
            if !drafts.is_empty() {
                println!(
                    "\n{} draft lesson(s) are waiting for review; run `mw memory pending`.",
                    drafts.len()
                );
            }
            let doubted = memorywhale_cli::doubted_lessons(&conn)?;
            if !doubted.is_empty() {
                println!(
                    "\nThe evidence is against these lessons (see `mw memory evidence`). \
                     Retire one with `mw memory stale <id>`, or replace it with `mw memory supersede <id> <new-id>`:"
                );
                for (id, label, evidence) in &doubted {
                    println!(
                        "#{id}  {}  {}",
                        evidence.summary(),
                        memorywhale_cli::redact(label)
                    );
                }
            }
        }
        [action] if action == "pending" => {
            let pending = memorywhale_cli::pending_agent_notes(&conn)?;
            if pending.is_empty() {
                println!("mw: no lessons are waiting for review.");
            }
            for note in &pending {
                println!(
                    "#{}  {}  by {}\n    {}",
                    note.id,
                    memorywhale_cli::relative_age(&note.created_at),
                    note.author_name.as_deref().unwrap_or("an agent"),
                    memorywhale_cli::redact(&note.label)
                );
            }
            if !pending.is_empty() {
                println!("\nmw memory approve <id>   use it in notes, warnings, and search");
                println!("mw memory reject <id>    delete it");
            }
        }
        [action, id] if action == "approve" || action == "reject" => {
            let id: i64 = id
                .parse()
                .map_err(|_| format!("invalid memory id {id:?}"))?;
            // Only a lesson in the review queue: `reject` deletes the row.
            if !memorywhale_cli::pending_agent_notes(&conn)?
                .iter()
                .any(|note| note.id == id)
            {
                return Err(format!(
                    "memory #{id} is not waiting for review; see `mw memory pending`"
                ));
            }
            if action == "approve" {
                memorywhale_cli::approve_note(&conn, id)?;
                println!("mw: memory #{id} approved; notes, warnings, and search now use it.");
            } else {
                memorywhale_cli::reject_note(&conn, id)?;
                println!("mw: memory #{id} rejected and deleted.");
            }
        }
        _ => {
            return Err(
                "usage: mw memory suggest | mw memory pending | mw memory approve <id> | mw memory reject <id> \
                        | mw memory evidence [<id>] [--json] | mw memory publish | mw memory adopt \
                        | mw memory stale <id> | mw memory supersede <old-id> <new-id> \
                        | mw memory compact [--apply] [--min-session-bytes N] [--stale-days N] \
                        [--max-output-bytes N]"
                    .to_string(),
            )
        }
    }
    Ok(())
}

/// `mw memory evidence [<id>] [--json]`: what the store has observed about
/// each lesson, with a one-word verdict. Read-only; see
/// docs/reference/lesson-evidence.md for the counts and the words.
fn memory_evidence_cmd(conn: &rusqlite::Connection, args: &[String]) -> Result<(), String> {
    const USAGE: &str = "usage: mw memory evidence [<id>] [--json]";
    let mut json = false;
    let mut only: Option<i64> = None;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            value if value.starts_with('-') => return Err(USAGE.into()),
            value => {
                if only.is_some() {
                    return Err(USAGE.into());
                }
                only = Some(
                    value
                        .parse()
                        .map_err(|_| format!("invalid memory id {value:?}"))?,
                );
            }
        }
    }
    let evidence = memorywhale_cli::lesson_evidence(conn)?;
    let mut stmt = conn
        .prepare("SELECT id, label, approved, status, expires_at FROM bookmarks ORDER BY id DESC")
        .map_err(|e| format!("failed to read lessons: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })
        .map_err(|e| format!("failed to read lessons: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("failed to read lessons: {e}"))?;
    let rows: Vec<_> = rows
        .into_iter()
        .filter(|(id, ..)| only.is_none_or(|want| want == *id))
        .collect();
    if let Some(id) = only {
        if rows.is_empty() {
            return Err(format!("no lesson #{id}"));
        }
    }
    let state = |approved: i64, status: &str, expires: &Option<String>| -> &'static str {
        if approved == 0 {
            "pending"
        } else if status != "active" {
            if status == "stale" {
                "stale"
            } else {
                "superseded"
            }
        } else if expires.is_some() {
            "temporary"
        } else {
            "active"
        }
    };
    if json {
        let items: Vec<serde_json::Value> = rows
            .iter()
            .map(|(id, label, approved, status, expires)| {
                let e = evidence.get(id).cloned().unwrap_or_default();
                serde_json::json!({
                    "id": id,
                    "text": compare_text(label),
                    "state": state(*approved, status, expires),
                    "verdict": e.verdict(),
                    "helpful": e.helpful,
                    "doubted": e.doubted,
                    "quoted": e.quoted,
                    "worked": e.worked,
                    "failed": e.failed,
                    "delivered": e.delivered,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::to_string_pretty(&items).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    if rows.is_empty() {
        println!("mw: no lessons saved yet. `mw remember <text>` saves one.");
        return Ok(());
    }
    for (id, label, approved, status, expires) in &rows {
        let e = evidence.get(id).cloned().unwrap_or_default();
        let text: String = compare_text(label).chars().take(72).collect();
        println!(
            "#{id} {:<11} helpful {} doubted {} quoted {} worked {} failed {} delivered {}  [{}] {}",
            e.verdict().name(),
            e.helpful,
            e.doubted,
            e.quoted,
            e.worked,
            e.failed,
            e.delivered,
            state(*approved, status, expires),
            text
        );
    }
    println!();
    println!(
        "A delivery is not evidence. Verdicts need three observations (helpful, doubted, worked, failed); \
         see docs/reference/lesson-evidence.md."
    );
    Ok(())
}

/// `mw memory compact` — apply rule-of-thumb compaction to bulky evidence.
///
/// Dry-run by default: prints which sessions and command runs the policy
/// (memorywhale_core::policy) would shrink, with per-rule counts and byte
/// savings. `--apply` performs the UPDATEs. Compaction never deletes rows:
/// session transcripts are replaced by a marker (the raw file on disk is
/// untouched), and command output is head/tail-truncated around a marker.
fn memory_compact_cmd(conn: &Connection, args: &[String]) -> Result<(), String> {
    const MIN_COMPACTION_STREAM_BYTES: i64 = 128;
    let mut apply = false;
    let mut min_session_bytes: i64 = 256 * 1024;
    let mut stale_days: i64 = 180;
    let mut max_output_bytes: i64 = 64 * 1024;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--apply" => apply = true,
            "--help" | "-h" => {
                println!(
                    "usage: mw memory compact [--apply] [--min-session-bytes N] \
                     [--stale-days N] [--max-output-bytes N]"
                );
                return Ok(());
            }
            "--min-session-bytes" => {
                min_session_bytes = iter
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| "--min-session-bytes requires a number".to_string())?;
            }
            "--stale-days" => {
                stale_days = iter
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| "--stale-days requires a number".to_string())?;
            }
            "--max-output-bytes" => {
                max_output_bytes = iter
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| "--max-output-bytes requires a number".to_string())?;
            }
            other => {
                return Err(format!(
                    "unexpected argument {other:?}; see mw memory compact --help"
                ))
            }
        }
    }
    if min_session_bytes < 0
        || stale_days <= 0
        || max_output_bytes < MIN_COMPACTION_STREAM_BYTES * 2
    {
        return Err(format!(
            "compaction thresholds must be non-negative, stale-days positive, and \
                 max-output-bytes at least {}",
            MIN_COMPACTION_STREAM_BYTES * 2
        ));
    }

    use memorywhale_core::policy::{
        compact_output_stream, compacted_session_transcript, run_tier, session_tier, RunFacts, Tier,
    };

    // ---- sessions ----
    let mut sessions: Vec<(i64, String)> = Vec::new(); // (id, reason)
    {
        let mut stmt = conn
            .prepare("SELECT id, byte_count, status, transcript_path, transcript FROM sessions")
            .map_err(|e| format!("failed to scan sessions: {e}"))?;
        let rows: Vec<(i64, i64, String, String, String)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })
            .map_err(|e| format!("failed to scan sessions: {e}"))?
            .collect::<std::result::Result<_, _>>()
            .map_err(|e| e.to_string())?;
        for (id, byte_count, status, transcript_path, transcript) in rows {
            let transcript_path = Path::new(&transcript_path);
            if transcript == compacted_session_transcript(byte_count)
                || status == "recording"
                || byte_count <= min_session_bytes
                || !transcript_path.is_absolute()
                || !transcript_path.is_file()
            {
                continue;
            }
            let days_since_end: i64 = conn
                .query_row(
                    "SELECT CAST(julianday('now') - julianday(ended_at) AS INTEGER)
                     FROM sessions WHERE id = ?1 AND ended_at != ''",
                    params![id],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let has_lesson: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM bookmarks WHERE source_session_id = ?1 AND approved = 1)",
                    params![id],
                    |r| r.get(0),
                )
                .unwrap_or(false);
            let facts = memorywhale_core::policy::SessionFacts {
                byte_count,
                has_distilled_lesson: has_lesson,
                days_since_end,
            };
            if let Tier::Compact(reason) = session_tier(facts, min_session_bytes, stale_days) {
                sessions.push((id, reason.label().to_string()));
            }
        }
    }

    // ---- command runs ----
    let mut runs: Vec<(i64, String)> = Vec::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT r.id, COALESCE(r.exit_code, 1), r.error_fingerprint,
                        COALESCE(LENGTH(CAST(r.stdout AS BLOB)), 0),
                        COALESCE(LENGTH(CAST(r.stderr AS BLOB)), 0),
                        EXISTS(SELECT 1 FROM bookmarks b WHERE b.command_run_id = r.id)
                 FROM command_runs r",
            )
            .map_err(|e| format!("failed to scan command runs: {e}"))?;
        let rows: Vec<(i64, i64, Option<String>, i64, i64, bool)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, Option<i64>>(0)?.unwrap_or(0),
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, bool>(5)?,
                ))
            })
            .map_err(|e| format!("failed to scan command runs: {e}"))?
            .collect::<std::result::Result<_, _>>()
            .map_err(|e| e.to_string())?;
        for (id, exit_code, fingerprint, out_len, err_len, referenced) in rows {
            let facts = RunFacts {
                failed: exit_code != 0,
                has_error_fingerprint: fingerprint.is_some(),
                total_output_bytes: out_len + err_len,
                referenced_by_bookmark: referenced,
            };
            if let Tier::Compact(reason) = run_tier(facts, max_output_bytes) {
                runs.push((id, reason.label().to_string()));
            }
        }
    }

    // ---- report ----
    println!(
        "Compaction plan ({} session(s), {} command run(s)):",
        sessions.len(),
        runs.len()
    );
    for (id, reason) in &sessions {
        println!("  session #{id}: {reason}");
    }
    for (id, reason) in &runs {
        println!("  command #{id}: {reason}");
    }
    if sessions.is_empty() && runs.is_empty() {
        println!("Nothing to compact — every row is within policy.");
    }
    if !apply {
        println!(
            "Dry run only. Re-run with --apply to shrink these rows \
             (rows are never deleted; export first if unsure)."
        );
        return Ok(());
    }

    // ---- apply atomically ----
    conn.execute_batch("BEGIN IMMEDIATE")
        .map_err(|e| format!("failed to begin compaction transaction: {e}"))?;
    let apply_result: Result<(), String> = (|| {
        for (id, _) in &sessions {
            let original: i64 = conn
                .query_row(
                    "SELECT byte_count FROM sessions WHERE id = ?1",
                    params![id],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let marker = compacted_session_transcript(original);
            conn.execute(
                "UPDATE sessions SET transcript = ?1 WHERE id = ?2",
                params![marker, id],
            )
            .map_err(|e| format!("failed to compact session #{id}: {e}"))?;
        }
        for (id, _) in &runs {
            let (stdout, stderr): (String, String) = conn
                .query_row(
                    "SELECT stdout, stderr FROM command_runs WHERE id = ?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(|e| format!("failed to read command #{id}: {e}"))?;
            let new_stdout = compact_output_stream(&stdout, max_output_bytes / 2);
            let new_stderr = compact_output_stream(&stderr, max_output_bytes / 2);
            conn.execute(
                "UPDATE command_runs SET stdout = ?1, stderr = ?2 WHERE id = ?3",
                params![new_stdout, new_stderr, id],
            )
            .map_err(|e| format!("failed to compact command #{id}: {e}"))?;
        }
        Ok(())
    })();
    if let Err(error) = apply_result {
        let _ = conn.execute_batch("ROLLBACK");
        return Err(error);
    }
    conn.execute_batch("COMMIT")
        .map_err(|e| format!("failed to commit compaction: {e}"))?;
    println!(
        "mw: compacted {} session(s) and {} command run(s). Rows were preserved; \
         raw session files on disk were not touched.",
        sessions.len(),
        runs.len()
    );
    Ok(())
}

fn remember_cmd(args: &[String]) -> Result<(), String> {
    let force = args.iter().any(|a| a == "--force");
    let ttl_spec = args.iter().find_map(|a| a.strip_prefix("ttl:"));
    let text = args
        .iter()
        .filter(|a| a.as_str() != "--force" && !a.starts_with("ttl:"))
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    if text.trim().is_empty() {
        return Err("usage: mw remember <text> [ttl:7d] [--force]".to_string());
    }
    // Validate the TTL before saving so a bad duration never leaves a note behind.
    let expires_at = match ttl_spec {
        Some(spec) => {
            let d = memorywhale_cli::parse_since(spec)
                .map_err(|_| format!("invalid ttl:{spec}; use e.g. 7d, 24h, 2w"))?;
            Some((Utc::now() + d).to_rfc3339())
        }
        None => None,
    };
    let cwd = env::current_dir()
        .ok()
        .and_then(|path| path.to_str().map(ToOwned::to_owned));

    // Store-time duplicate check: don't silently pile up the same lesson twice.
    // Read-only — never merges or deletes; `--force` keeps both. If the db can't
    // be opened here, skip the check and let `remember` surface the real error.
    if !force {
        if let Ok(conn) = open_session_db() {
            match memorywhale_core::sqlite::load_memories(&conn) {
                Ok(mems) => {
                    if let Some((sim, existing)) = memorywhale_cli::nearest_similar(&mems, &text) {
                        if sim >= memorywhale_cli::DEDUP_SIMILARITY {
                            let snippet: String = existing.text.chars().take(100).collect();
                            return Err(format!(
                                "a similar memory already exists (#{} · {:.0}% overlap):\n  \"{}\"\nnot saved (near-duplicate). Re-run with `mw remember --force` to save it anyway.",
                                existing.id,
                                sim * 100.0,
                                memorywhale_cli::redact(&snippet),
                            ));
                        }
                    }
                }
                Err(error) => {
                    eprintln!("mw: could not check for duplicate memories; continuing: {error}")
                }
            }
        }
    }

    let id = memorywhale_cli::remember(&text, cwd.as_deref())?;
    // Shell-invoked lessons stay available immediately, including agent lessons.
    let agent = if env::var_os("CLAUDECODE").is_some() {
        Some("claude-code")
    } else if env::var_os("CODEX_THREAD_ID").is_some() {
        Some("codex")
    } else {
        None
    };
    if let Some(agent) = agent {
        if let Ok(conn) = open_session_db() {
            let _ = conn.execute(
                "UPDATE bookmarks SET author_kind = 'agent', author_name = ?2 WHERE id = ?1",
                params![id, agent],
            );
        }
    }
    if let Some(exp) = &expires_at {
        if let Ok(conn) = open_session_db() {
            let _ = memorywhale_cli::set_note_expiry(&conn, id, Some(exp));
        }
    }
    // Echo back what was actually stored (redacted), not the raw input.
    let suffix = expires_at
        .as_deref()
        .map(|e| format!(" (expires {})", &e[..10.min(e.len())]))
        .unwrap_or_default();
    println!(
        "mw: remembered #{id}: {}{}",
        memorywhale_cli::redact(&text),
        suffix
    );
    Ok(())
}

fn replay_command(args: &[String]) -> Result<(), String> {
    let id: i64 = args
        .first()
        .ok_or_else(|| "usage: mw replay <command-run-id>".to_string())?
        .parse()
        .map_err(|_| "command-run-id must be a number".to_string())?;
    // Accept the namespaced id `mw search` prints (#1000000007) as well.
    let id = match memorywhale_core::sqlite::decode_id(id) {
        (memorywhale_core::sqlite::Source::Command, real_id) => real_id,
        (memorywhale_core::sqlite::Source::Document, _) => id,
        (other, _) => {
            return Err(format!(
                "#{id} is a {} memory, not a command run; only command runs can be replayed",
                other.tag()
            ))
        }
    };
    let conn = open_session_db()?;
    let (argv_json, cwd): (String, Option<String>) = conn
        .query_row(
            "SELECT argv_json, cwd FROM command_runs WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|err| format!("failed to read command run #{id}: {err}"))?;
    let argv: Vec<String> =
        serde_json::from_str(&argv_json).map_err(|err| format!("bad stored argv: {err}"))?;
    if argv.is_empty() {
        return Err(format!("command run #{id} has no argv"));
    }

    println!("mw: replaying #{}: {}", id, argv.join(" "));
    let mut command = Command::new(&argv[0]);
    command.args(&argv[1..]);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    let status = command
        .status()
        .map_err(|err| format!("failed to replay command: {err}"))?;
    println!("mw: replay exited with {}", status);
    Ok(())
}

fn seed_demo() -> Result<(), String> {
    let conn = open_session_db()?;
    let now = Utc::now().to_rfc3339();
    let demo_notes = "project:demo host:jetson runtime:host";
    let demo_stderr = "error: failed to build\\nNo package 'libsoup-3.0' found\\n";
    conn.execute(
        "INSERT INTO command_runs (command, argv_json, cwd, exit_code, stdout, stderr, notes, created_at, error_fingerprint)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            "cargo",
            serde_json::to_string(&vec!["cargo", "check"]).unwrap(),
            "/demo/MemoryWhale",
            101_i64,
            "",
            demo_stderr,
            demo_notes,
            now,
            memorywhale_cli::error_fingerprint("cargo", demo_stderr)
        ],
    )
    .map_err(|err| format!("failed to insert demo command: {err}"))?;
    let run_id = conn.last_insert_rowid();
    for (position, value) in ["cargo", "check"].iter().enumerate() {
        conn.execute(
            "INSERT INTO command_arguments (command_run_id, position, value) VALUES (?1, ?2, ?3)",
            params![run_id, position as i64, value],
        )
        .map_err(|err| format!("failed to insert demo argument: {err}"))?;
    }
    conn.execute(
        "INSERT INTO bookmarks (label, cwd, created_at) VALUES (?1, ?2, ?3)",
        params![
            "Tauri build failed here; install missing Linux packages.",
            "/demo/MemoryWhale",
            Utc::now().to_rfc3339()
        ],
    )
    .map_err(|err| format!("failed to insert demo bookmark: {err}"))?;
    println!("mw: demo memory inserted. Run `mw search cargo` to find the sample command.");
    Ok(())
}

fn handoff_cmd(args: &[String]) -> Result<(), String> {
    let mut ids = Vec::new();
    let mut format = "markdown";
    let mut output = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--ids" => {
                ids = it
                    .next()
                    .ok_or("--ids requires values")?
                    .split(',')
                    .map(str::to_owned)
                    .collect()
            }
            "--format" => format = it.next().ok_or("--format requires value")?,
            "--output" | "-o" => output = Some(it.next().ok_or("--output requires path")?),
            _ => return Err(format!("unknown handoff option {a}")),
        }
    }
    let path = output.ok_or("handoff requires --output FILE")?;
    let conn = open_session_db()?;
    memorywhale_cli::handoff::export(&conn, &ids, format, std::path::Path::new(path))?;
    println!("mw: wrote handoff {path}");
    Ok(())
}

fn create_export_bundle(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let mut dir = parent.join(name);
    let mut suffix = 1;
    loop {
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                dir = parent.join(format!("{name}-{suffix}"));
                suffix += 1;
            }
            Err(err) => return Err(format!("failed to create bundle dir: {err}")),
        }
    }
}

fn export_memory(args: &[String]) -> Result<(), String> {
    let (project, project_name) = match args {
        [] => (None, None),
        [selector] => (Some(selector.clone()), Some(transfer::project(selector)?)),
        _ => return Err("usage: mw export [project:NAME]".to_string()),
    };
    // Ensure the store exists and is migrated before snapshotting.
    drop(open_session_db()?);
    let export_dir = memorywhale_dir()?.join("exports");
    fs::create_dir_all(&export_dir)
        .map_err(|err| format!("failed to create exports dir: {err}"))?;
    let stamp = Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let base = project
        .as_deref()
        .unwrap_or("all")
        .replace([':', '/', '\\', ' '], "-");
    let bundle_dir = create_export_bundle(&export_dir, &format!("{base}-{stamp}"))?;
    let transcripts_dir = bundle_dir.join("transcripts");
    fs::create_dir(&transcripts_dir)
        .map_err(|err| format!("failed to create transcripts dir: {err}"))?;
    let markdown_path = bundle_dir.join("memory.md");
    let json_path = bundle_dir.join("memory.json");
    let sqlite_path = bundle_dir.join("memorywhale.sqlite3");
    let sqlite_str = sqlite_path
        .to_str()
        .ok_or_else(|| "export path is not valid UTF-8".to_string())?;
    if let Some(name) = project_name {
        transfer::snapshot(sqlite_str, name)?;
    } else {
        snapshot_to(sqlite_str)?;
        memorywhale_cli::restrict_path_permissions(&sqlite_path, false)?;
    }
    // Render Markdown, JSON, and transcripts directly from the exported snapshot so
    // every artifact matches the exact same project boundary and WAL-consistent state.
    let conn = memorywhale_cli::storage::open_read_only(&sqlite_path)?;

    let mut md = String::from("# MemoryWhale Debug Bundle\n\n");
    let mut commands = Vec::new();
    let mut sessions = Vec::new();
    let mut stmt = conn
        .prepare(
            "SELECT id, command, argv_json, cwd, exit_code, stdout, stderr, notes, created_at, agent
             FROM command_runs
             ORDER BY id",
        )
        .map_err(|err| format!("failed to prepare command export: {err}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, String>(8)?,
                r.get::<_, Option<String>>(9)?,
            ))
        })
        .map_err(|err| format!("failed to export commands: {err}"))?;
    for row in rows {
        let (id, command, argv_json, cwd, exit_code, stdout, stderr, notes, created_at, agent) =
            row.map_err(|err| format!("command row error: {err}"))?;
        let argv: Vec<String> = serde_json::from_str(&argv_json).unwrap_or_default();
        md.push_str(&format!(
            "## Command #{id}: `{}`\n\n- when: `{created_at}`\n- agent: `{}`\n- cwd: `{}`\n- exit: `{:?}`\n- notes: {}\n\n```text\n{}\n{}\n```\n\n",
            argv.join(" "),
            memorywhale_core::provenance::label(agent.as_deref()),
            cwd.clone().unwrap_or_default(),
            exit_code,
            notes,
            stdout,
            stderr
        ));
        commands.push(serde_json::json!({
            "id": id,
            "command": command,
            "argv": argv,
            "cwd": cwd,
            "exit_code": exit_code,
            "stdout": stdout,
            "stderr": stderr,
            "notes": notes,
            "created_at": created_at,
            "agent": agent
        }));
    }

    let mut stmt = conn
        .prepare(
            "SELECT id, transcript_path, transcript, notes, started_at, ended_at, byte_count, status
             FROM sessions
             ORDER BY id",
        )
        .map_err(|err| format!("failed to prepare session export: {err}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, String>(7)?,
            ))
        })
        .map_err(|err| format!("failed to export sessions: {err}"))?;
    for row in rows {
        let (id, transcript_path, transcript, notes, started_at, ended_at, byte_count, status) =
            row.map_err(|err| format!("session row error: {err}"))?;
        let transcript_file = transcripts_dir.join(format!("session-{id}.txt"));
        fs::write(&transcript_file, &transcript)
            .map_err(|err| format!("failed to write transcript export: {err}"))?;
        md.push_str(&format!(
            "## Session #{id}\n\n- started: `{started_at}`\n- ended: `{ended_at}`\n- status: `{status}`\n- bytes: `{byte_count}`\n- notes: {notes}\n- transcript: `{}`\n\n",
            transcript_file
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("transcript.txt")
        ));
        sessions.push(serde_json::json!({
            "id": id,
            "transcript_path": transcript_path,
            "exported_transcript": transcript_file.file_name().and_then(|name| name.to_str()).unwrap_or("transcript.txt"),
            "notes": notes,
            "started_at": started_at,
            "ended_at": ended_at,
            "byte_count": byte_count,
            "status": status
        }));
    }

    fs::write(&markdown_path, md)
        .map_err(|err| format!("failed to write markdown export: {err}"))?;
    fs::write(
        &json_path,
        serde_json::to_string_pretty(&serde_json::json!({
            "project": project,
            "commands": commands,
            "sessions": sessions
        }))
        .map_err(|err| format!("failed to encode JSON export: {err}"))?,
    )
    .map_err(|err| format!("failed to write JSON export: {err}"))?;
    println!("mw: exported debug bundle {}", bundle_dir.display());
    Ok(())
}

fn global_cmd(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("on") => global_on(),
        Some("off") => global_off(),
        Some("status") | None => global_status(),
        Some(other) => Err(format!(
            "unknown subcommand {other:?}; usage: mw global [on|off|status]"
        )),
    }
}

// ---------------------------------------------------------------------------
// `mw hooks` — the lightweight always-on capture tier.
//
// Supports bash, zsh, fish, PowerShell (`mw hooks install pwsh`) and cmd.exe
// through Clink (`mw hooks install cmd`, in memorywhale_cli::cmd_hook).
// ---------------------------------------------------------------------------

// In-crate so they ship inside the published package (an include_str! that
// reached ../../../../linux/ broke `cargo publish`, which only packages crate
// files). `linux/install.sh` and the .deb reference this same copy.
const HOOK_SH: &str = include_str!("../../shell/memorywhale.sh");
const HOOK_FISH: &str = include_str!("../../shell/memorywhale.fish");
const HOOK_PS1: &str = include_str!("../../shell/memorywhale.ps1");
const HOOK_BEGIN: &str = "# >>> memorywhale shell hooks >>>";
const HOOK_END: &str = "# <<< memorywhale shell hooks <<<";

/// The PowerShell profile (`$PROFILE`, current-user/current-host). `#` starts a
/// comment in PowerShell too, so the shared HOOK_BEGIN/HOOK_END markers work
/// as-is.
///
/// On Windows the two shells keep separate profiles under the Documents folder
/// (which is often redirected to OneDrive): `pwsh` (PowerShell 7) reads
/// `Documents\PowerShell`, the built-in `powershell` (Windows PowerShell 5.1)
/// reads `Documents\WindowsPowerShell`. PowerShell on Unix uses
/// ~/.config/powershell.
fn powershell_profile(home: &Path, windows_powershell: bool) -> PathBuf {
    let file = "Microsoft.PowerShell_profile.ps1";
    if cfg!(windows) {
        let documents = memorywhale_cli::documents_dir().unwrap_or_else(|| home.join("Documents"));
        let folder = if windows_powershell {
            "WindowsPowerShell"
        } else {
            "PowerShell"
        };
        documents.join(folder).join(file)
    } else {
        home.join(".config").join("powershell").join(file)
    }
}

/// (shell name, rc file, generated hook file, hook script body).
/// `explicit` is an optional shell argument (`mw hooks install pwsh`); when
/// absent we fall back to `$SHELL` detection. PowerShell is never in `$SHELL`,
/// so it must be requested explicitly.
fn hook_target(
    explicit: Option<&str>,
) -> Result<(&'static str, PathBuf, PathBuf, &'static str), String> {
    let home = memorywhale_cli::home_dir()
        .ok_or_else(|| "could not resolve home directory".to_string())?;
    let hooks_dir = memorywhale_dir()?;
    let name = match explicit {
        Some(arg) => arg.to_lowercase(),
        None => {
            let shell = env::var("SHELL").unwrap_or_default();
            let name = shell.rsplit('/').next().unwrap_or_default().to_string();
            // Native Windows terminals set no $SHELL (Git Bash does); the shell
            // there is the built-in Windows PowerShell.
            if name.is_empty() && cfg!(windows) {
                "powershell".to_string()
            } else {
                name
            }
        }
    };
    if name.contains("pwsh") || name.contains("powershell") {
        let windows_powershell = !name.contains("pwsh");
        Ok((
            "powershell",
            powershell_profile(&home, windows_powershell),
            powershell_hook_path()?,
            HOOK_PS1,
        ))
    } else if name.contains("fish") {
        Ok((
            "fish",
            home.join(".config").join("fish").join("config.fish"),
            hooks_dir.join("memorywhale.fish"),
            HOOK_FISH,
        ))
    } else if name.contains("zsh") {
        Ok((
            "zsh",
            home.join(".zshrc"),
            hooks_dir.join("memorywhale.sh"),
            HOOK_SH,
        ))
    } else if explicit.is_some_and(|a| !a.contains("bash")) {
        Err(format!(
            "unknown shell {name:?}; supported: bash, zsh, fish, pwsh (PowerShell 7), powershell (Windows PowerShell 5.1), cmd (cmd.exe, with Clink)"
        ))
    } else {
        Ok((
            "bash",
            home.join(".bashrc"),
            hooks_dir.join("memorywhale.sh"),
            HOOK_SH,
        ))
    }
}

/// `text` as a double-quoted PowerShell string written in ASCII only.
///
/// Windows PowerShell 5.1 reads a profile without a byte order mark in the
/// system's ANSI code page, so a path with `é` or `ü` written as UTF-8 (the
/// data folder under `C:\Users\José`, say) turns into another path there, and
/// the hook silently never loads. `$([char]0xE9)` means the same character in
/// any encoding and in both PowerShell versions. `` ` ``, `$` and `"` are
/// escaped so they stay literal in the string.
fn powershell_string(text: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '`' | '$' | '"' => {
                out.push('`');
                out.push(ch);
            }
            ' '..='~' => out.push(ch),
            _ if u32::from(ch) <= 0xFFFF => {
                let _ = write!(out, "$([char]0x{:04X})", u32::from(ch));
            }
            _ => {
                let _ = write!(out, "$([char]::ConvertFromUtf32(0x{:X}))", u32::from(ch));
            }
        }
    }
    out.push('"');
    out
}

fn hook_block(shell: &str, hook_path: &str) -> String {
    let source_line = match shell {
        "fish" => format!("test -f \"{hook_path}\"; and source \"{hook_path}\""),
        // PowerShell: dot-source the generated hook when it exists.
        "powershell" => {
            let path = powershell_string(hook_path);
            format!("if (Test-Path {path}) {{ . {path} }}")
        }
        _ => format!("[ -f \"{hook_path}\" ] && . \"{hook_path}\""),
    };
    format!("{HOOK_BEGIN}\n# Managed by `mw hooks` — edit above/below, not inside.\n{source_line}\n{HOOK_END}\n")
}

/// Drop the managed block (and only that) from an rc file's text.
fn strip_hook_block(rc: &str) -> String {
    let mut out = String::with_capacity(rc.len());
    let mut skipping = false;
    for line in rc.split_inclusive('\n') {
        if line.trim() == HOOK_BEGIN {
            skipping = true;
            continue;
        }
        if skipping {
            if line.trim() == HOOK_END {
                skipping = false;
            }
            continue;
        }
        out.push_str(line);
    }
    out
}

fn hooks_cmd(args: &[String]) -> Result<(), String> {
    // Optional trailing shell arg: `mw hooks install pwsh`. PowerShell isn't in
    // $SHELL, so it must be named explicitly.
    let shell_arg = args.get(1).map(String::as_str);
    // cmd.exe has no rc file; it is hooked through Clink and AutoRun instead.
    let is_cmd = shell_arg
        .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "cmd" | "cmd.exe" | "clink"));
    const USAGE: &str =
        "usage: mw hooks install|uninstall|status [bash|zsh|fish|pwsh|powershell|cmd]";
    match args.first().map(String::as_str) {
        Some("install") if is_cmd => memorywhale_cli::cmd_hook::install(),
        Some("uninstall") | Some("remove") if is_cmd => memorywhale_cli::cmd_hook::uninstall(),
        Some("status") if is_cmd => memorywhale_cli::cmd_hook::status(),
        Some("install") => hooks_install(shell_arg),
        Some("uninstall") | Some("remove") => hooks_uninstall(shell_arg),
        Some("status") => hooks_status(shell_arg),
        Some(other) => Err(format!("unknown subcommand {other:?}; {USAGE}")),
        None => Err(USAGE.to_string()),
    }
}

fn hooks_status(shell_arg: Option<&str>) -> Result<(), String> {
    let (shell, rc_path, hook_path, _) = hook_target(shell_arg)?;
    let wired = rc_has_hook_block(&rc_path);
    let installed = wired && hook_path.is_file();
    println!(
        "{shell} hook: {}",
        if installed {
            "installed"
        } else {
            "not installed"
        }
    );
    println!(
        "  rc file: {}{}",
        rc_path.display(),
        if wired { "" } else { " (no mw block)" }
    );
    println!(
        "  hook:    {}{}",
        hook_path.display(),
        if hook_path.is_file() {
            ""
        } else {
            " (missing)"
        }
    );
    Ok(())
}

/// The generated PowerShell hook script, shared by `mw hooks install pwsh`,
/// `mw hooks install powershell` and, on Windows, `mw global on`.
fn powershell_hook_path() -> Result<PathBuf, String> {
    Ok(memorywhale_dir()?.join("memorywhale.ps1"))
}

/// Write a generated hook script into the data directory and return its path
/// as the string the rc-file block sources.
fn write_hook_script(hook_path: &Path, body: &str) -> Result<String, String> {
    if let Some(parent) = hook_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("failed to create data dir: {e}"))?;
    }
    fs::write(hook_path, body).map_err(|e| format!("failed to write hook script: {e}"))?;
    hook_path
        .to_str()
        .map(ToOwned::to_owned)
        .ok_or_else(|| "hook path is not valid UTF-8".to_string())
}

/// Whether an rc file's text carries the managed hook block.
fn has_hook_block(rc: &str) -> bool {
    rc.lines().any(|line| line.trim() == HOOK_BEGIN)
}

/// How a startup file `mw` edits is stored, so writing it back keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RcEncoding {
    Utf8,
    /// UTF-16 LE with a byte order mark: what Windows PowerShell 5.1 writes
    /// with `>`, `>>` and `Out-File`, so many PowerShell profiles are in it.
    Utf16Le,
}

const UTF16LE_BOM: [u8; 2] = [0xFF, 0xFE];

fn decode_rc(bytes: &[u8]) -> Option<(String, RcEncoding)> {
    let (text, encoding) = if let Some(body) = bytes.strip_prefix(&UTF16LE_BOM) {
        let (pairs, rest) = body.as_chunks::<2>();
        if !rest.is_empty() {
            return None;
        }
        let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
        (String::from_utf16(&units).ok()?, RcEncoding::Utf16Le)
    } else {
        (
            std::str::from_utf8(bytes).ok()?.to_owned(),
            RcEncoding::Utf8,
        )
    };
    // UTF-32 LE shares the UTF-16 LE prefix, and BOM-less UTF-16 can look like UTF-8.
    (!text.contains('\0')).then_some((text, encoding))
}

fn encode_rc(text: &str, encoding: RcEncoding) -> Vec<u8> {
    match encoding {
        RcEncoding::Utf8 => text.as_bytes().to_vec(),
        RcEncoding::Utf16Le => UTF16LE_BOM
            .into_iter()
            .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
            .collect(),
    }
}

/// Read a startup file `mw` is about to edit. A missing file is empty. A file
/// that can't be read as text is an error, so it is never replaced by the
/// managed block alone.
fn read_rc(rc_path: &Path) -> Result<(String, RcEncoding), String> {
    match fs::read(rc_path) {
        Ok(bytes) => decode_rc(&bytes).ok_or_else(|| {
            format!(
                "{} contains NULs or uses an unsupported encoding, so mw left it unchanged. Save it as UTF-8 or UTF-16 LE with a BOM and try again.",
                rc_path.display()
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok((String::new(), RcEncoding::Utf8))
        }
        Err(e) => Err(format!("failed to read {}: {e}", rc_path.display())),
    }
}

/// Whether the startup file at `rc_path` carries the managed hook block.
fn rc_has_hook_block(rc_path: &Path) -> bool {
    read_rc(rc_path).is_ok_and(|(text, _)| has_hook_block(&text))
}

/// Leave exactly one managed block in `rc_path`, replacing any earlier one.
fn wire_hook_block(rc_path: &Path, shell: &str, hook_str: &str) -> Result<(), String> {
    let (existing, encoding) = read_rc(rc_path)?;
    if let Some(parent) = rc_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    // Idempotent: strip any previous block first, then append exactly one.
    let mut updated = strip_hook_block(&existing);
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(&hook_block(shell, hook_str));
    fs::write(rc_path, encode_rc(&updated, encoding))
        .map_err(|e| format!("failed to update {}: {e}", rc_path.display()))
}

/// Remove the managed block from `rc_path` and nothing else. Returns whether
/// there was one. Missing or unreadable files are left alone.
fn unwire_hook_block(rc_path: &Path) -> Result<bool, String> {
    let Ok((existing, encoding)) = read_rc(rc_path) else {
        return Ok(false);
    };
    let updated = strip_hook_block(&existing);
    if updated == existing {
        return Ok(false);
    }
    fs::write(rc_path, encode_rc(&updated, encoding))
        .map_err(|e| format!("failed to update {}: {e}", rc_path.display()))?;
    Ok(true)
}

fn hooks_install(shell_arg: Option<&str>) -> Result<(), String> {
    let (shell, rc_path, hook_path, body) = hook_target(shell_arg)?;
    let hook_str = write_hook_script(&hook_path, body)?;
    wire_hook_block(&rc_path, shell, &hook_str)?;

    println!("mw: lightweight shell hooks INSTALLED ({shell}).");
    println!("  rc file: {}", rc_path.display());
    println!("  hook:    {hook_str}");
    println!(
        "  Records command, cwd, exit code and duration. No output — use `mw --live` for that."
    );
    println!("  Open a NEW terminal to start capturing.");
    Ok(())
}

fn hooks_uninstall(shell_arg: Option<&str>) -> Result<(), String> {
    let (shell, rc_path, hook_path, _) = hook_target(shell_arg)?;
    let changed = unwire_hook_block(&rc_path)?;
    let _ = fs::remove_file(&hook_path);
    if changed {
        println!(
            "mw: shell hooks REMOVED from {} ({shell}).",
            rc_path.display()
        );
    } else {
        println!(
            "mw: no shell hook block found in {} — nothing to do.",
            rc_path.display()
        );
    }
    Ok(())
}

/// Shell startup file to wire the hook into, chosen from $SHELL (zsh vs bash).
fn shell_rc_path() -> Result<PathBuf, String> {
    let home = memorywhale_cli::home_dir()
        .ok_or_else(|| "could not resolve home directory".to_string())?;
    let shell = env::var("SHELL").unwrap_or_default();
    let is_zsh = shell
        .rsplit('/')
        .next()
        .is_some_and(|name| name.contains("zsh"));
    Ok(home.join(if is_zsh { ".zshrc" } else { ".bashrc" }))
}

fn global_hook_path() -> Result<PathBuf, String> {
    Ok(memorywhale_dir()?.join("global-hook.sh"))
}

fn global_enabled_path() -> Result<PathBuf, String> {
    Ok(memorywhale_dir()?.join("global-enabled"))
}

const RC_MARKER: &str = "# memorywhale-global";

/// The POSIX-sh hook sourced by every interactive shell. It records only when
/// the enabled flag exists, `mw` is on PATH, the shell is interactive, and it
/// isn't already inside a recording (MW_RECORDING guard prevents any loop).
fn hook_contents(enabled_path: &str) -> String {
    format!(
        "# MemoryWhale global recording hook (managed by `mw global` — do not edit)\n\
         if [ -z \"$MW_RECORDING\" ] && [ -f \"{enabled_path}\" ] && command -v mw >/dev/null 2>&1 && case $- in *i*) true;; *) false;; esac && [ -t 0 ]; then\n\
         \x20   export MW_RECORDING=1\n\
         \x20   exec mw --notes \"auto session ($(basename \"$PWD\"))\"\n\
         fi\n"
    )
}

fn global_on() -> Result<(), String> {
    match global_capture() {
        GlobalCapture::Sessions => global_sessions_on(),
        GlobalCapture::PowerShellHooks => {
            global_powershell_on(&powershell_targets(pwsh_on_path())?)
        }
    }
}

fn global_off() -> Result<(), String> {
    match global_capture() {
        GlobalCapture::Sessions => global_sessions_off(),
        GlobalCapture::PowerShellHooks => global_powershell_off(&powershell_targets(true)?),
    }
}

fn global_status() -> Result<(), String> {
    match global_capture() {
        GlobalCapture::Sessions => global_sessions_status()?,
        GlobalCapture::PowerShellHooks => {
            global_powershell_status(&powershell_targets(pwsh_on_path())?)?
        }
    }

    let cwd = env::current_dir().unwrap_or_default();
    let gate = memorywhale_cli::capture_rule(&cwd);
    println!();
    println!(
        "capture mode here ({}): {}",
        cwd.display(),
        gate.mode.as_str()
    );
    println!("  rule: {}", gate.source);
    Ok(())
}

/// What `mw global` turns on for every new terminal. Unix wires a whole
/// recorded session into the shell startup file. On native Windows it wires
/// per-command PowerShell capture (the `mw hooks` block); `mw` records a
/// session there on request (ConPTY), but wiring every new PowerShell window
/// to start inside one is not offered yet. That would be `Sessions` here.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GlobalCapture {
    Sessions,
    PowerShellHooks,
}

/// (enabled, wired), for `mw doctor` and onboarding. Sessions: the enabled flag
/// exists and the shell rc file sources the hook. PowerShell hooks: the hook
/// script exists and at least one managed profile carries the block.
fn global_enabled_and_wired() -> (bool, bool) {
    match global_capture() {
        GlobalCapture::Sessions => {
            let enabled = global_enabled_path().map(|p| p.exists()).unwrap_or(false);
            let wired = shell_rc_path()
                .ok()
                .and_then(|rc| fs::read_to_string(rc).ok())
                .is_some_and(|c| c.contains(RC_MARKER));
            (enabled, wired)
        }
        GlobalCapture::PowerShellHooks => {
            let enabled = powershell_hook_path().is_ok_and(|path| path.exists());
            let wired = powershell_targets(true)
                .unwrap_or_default()
                .iter()
                .any(|target| profile_wired(&target.profile));
            (enabled, wired)
        }
    }
}

fn global_capture() -> GlobalCapture {
    if cfg!(windows) {
        GlobalCapture::PowerShellHooks
    } else {
        GlobalCapture::Sessions
    }
}

/// One PowerShell profile `mw global` manages on Windows.
#[derive(Debug, PartialEq, Eq)]
struct PowerShellTarget {
    /// Human name, e.g. "Windows PowerShell 5.1".
    label: &'static str,
    /// The current-user/current-host profile `mw hooks install` writes.
    profile: PathBuf,
    /// Whether this shell is installed, so `on` should wire it. Windows
    /// PowerShell ships with Windows; PowerShell 7 only when `pwsh` is on PATH.
    installed: bool,
}

/// The profiles `mw global` manages: Windows PowerShell 5.1 always, PowerShell 7
/// when it is installed. Both are listed so `off` and `status` see a block left
/// in a PowerShell 7 profile even after `pwsh` is uninstalled.
fn powershell_targets_in(home: &Path, pwsh_installed: bool) -> Vec<PowerShellTarget> {
    vec![
        PowerShellTarget {
            label: "Windows PowerShell 5.1",
            profile: powershell_profile(home, true),
            installed: true,
        },
        PowerShellTarget {
            label: "PowerShell 7",
            profile: powershell_profile(home, false),
            installed: pwsh_installed,
        },
    ]
}

fn powershell_targets(pwsh_installed: bool) -> Result<Vec<PowerShellTarget>, String> {
    let home = memorywhale_cli::home_dir()
        .ok_or_else(|| "could not resolve home directory".to_string())?;
    Ok(powershell_targets_in(&home, pwsh_installed))
}

/// Whether PowerShell 7 (`pwsh`) is on PATH.
fn pwsh_on_path() -> bool {
    let names: &[&str] = if cfg!(windows) {
        &["pwsh.exe", "pwsh"]
    } else {
        &["pwsh"]
    };
    // symlink_metadata, not is_file: a Microsoft Store install puts `pwsh.exe`
    // in WindowsApps as an app-execution alias, which can't be followed.
    env::var_os("PATH").is_some_and(|path| {
        env::split_paths(&path).any(|dir| {
            names.iter().any(|name| {
                dir.join(name)
                    .symlink_metadata()
                    .is_ok_and(|meta| !meta.is_dir())
            })
        })
    })
}

fn profile_wired(profile: &Path) -> bool {
    rc_has_hook_block(profile)
}

fn global_powershell_on(targets: &[PowerShellTarget]) -> Result<(), String> {
    let hook_str = write_hook_script(&powershell_hook_path()?, HOOK_PS1)?;
    println!("mw: always-on PowerShell capture ENABLED.");
    for target in targets {
        if target.installed {
            let already = profile_wired(&target.profile);
            wire_hook_block(&target.profile, "powershell", &hook_str)?;
            println!(
                "  {}: {}{}",
                target.label,
                target.profile.display(),
                if already { " (already wired)" } else { "" }
            );
        } else {
            println!(
                "  {}: `pwsh` not found on PATH, skipped (run `mw global on` again after installing it)",
                target.label
            );
        }
    }
    println!("  hook: {hook_str}");
    println!(
        "  Records each command, its folder, exit code and duration. No output — use `mw-run <command>` for that."
    );
    println!("  Open a NEW PowerShell window to start capturing.");
    Ok(())
}

fn global_powershell_off(targets: &[PowerShellTarget]) -> Result<(), String> {
    let mut removed = Vec::new();
    for target in targets {
        if unwire_hook_block(&target.profile)? {
            removed.push(target);
        }
    }
    let _ = fs::remove_file(powershell_hook_path()?);
    if removed.is_empty() {
        println!(
            "mw: always-on PowerShell capture was not wired into any profile — nothing to remove."
        );
    } else {
        println!("mw: always-on PowerShell capture DISABLED.");
        for target in removed {
            println!(
                "  removed from {}: {}",
                target.label,
                target.profile.display()
            );
        }
        println!("  (Already-open PowerShell windows keep capturing until you close them.)");
    }
    println!("  Re-enable anytime with: mw global on");
    Ok(())
}

fn global_powershell_status(targets: &[PowerShellTarget]) -> Result<(), String> {
    let hook_path = powershell_hook_path()?;
    let hook_exists = hook_path.exists();
    let mut any_wired = false;
    let mut lines = Vec::new();
    for target in targets {
        let wired = profile_wired(&target.profile);
        any_wired |= wired;
        let note = if !wired && !target.installed {
            " (pwsh not found on PATH)"
        } else {
            ""
        };
        lines.push(format!(
            "{} profile {}: {}{note}",
            target.label,
            target.profile.display(),
            if wired { "wired" } else { "not wired" }
        ));
    }
    let on = any_wired && hook_exists;
    println!(
        "always-on PowerShell capture: {}",
        if on { "ON" } else { "OFF" }
    );
    for line in lines {
        println!("{line}");
    }
    println!(
        "hook script: {}",
        if hook_exists {
            hook_path.display().to_string()
        } else {
            format!("{} (not installed yet)", hook_path.display())
        }
    );
    if !on {
        println!("run `mw global on` to set it up.");
    }
    Ok(())
}

fn global_sessions_on() -> Result<(), String> {
    let hook_path = global_hook_path()?;
    let enabled_path = global_enabled_path()?;
    let rc_path = shell_rc_path()?;

    if let Some(parent) = hook_path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("failed to create data dir: {err}"))?;
    }
    let hook_str = hook_path
        .to_str()
        .ok_or_else(|| "hook path is not valid UTF-8".to_string())?;
    let enabled_str = enabled_path
        .to_str()
        .ok_or_else(|| "enabled-flag path is not valid UTF-8".to_string())?;

    fs::write(&hook_path, hook_contents(enabled_str))
        .map_err(|err| format!("failed to write hook: {err}"))?;

    let existing = fs::read_to_string(&rc_path).unwrap_or_default();
    let already_wired = existing.contains(RC_MARKER);
    if !already_wired {
        use std::io::Write;
        let line = format!("\n[ -f \"{hook_str}\" ] && . \"{hook_str}\"  {RC_MARKER}\n");
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&rc_path)
            .map_err(|err| format!("failed to open {}: {err}", rc_path.display()))?;
        file.write_all(line.as_bytes())
            .map_err(|err| format!("failed to update {}: {err}", rc_path.display()))?;
    }

    fs::write(&enabled_path, "enabled\n")
        .map_err(|err| format!("failed to write enabled flag: {err}"))?;

    println!("mw: global recording ENABLED.");
    if !already_wired {
        println!("  wired into: {}", rc_path.display());
    } else {
        println!("  already wired into: {} (re-enabled)", rc_path.display());
    }
    println!("  hook: {hook_str}");
    println!(
        "  Open a NEW terminal (or run `source {}`) to start auto-recording.",
        rc_path.display()
    );
    Ok(())
}

fn global_sessions_off() -> Result<(), String> {
    let enabled_path = global_enabled_path()?;
    if enabled_path.exists() {
        fs::remove_file(&enabled_path)
            .map_err(|err| format!("failed to remove enabled flag: {err}"))?;
    }
    println!("mw: global recording DISABLED. New terminals will not auto-record.");
    println!("  (Any already-open recording sessions continue until you exit.)");
    println!("  Re-enable anytime with: mw global on");
    Ok(())
}

fn global_sessions_status() -> Result<(), String> {
    let enabled = global_enabled_path()?.exists();
    let hook_path = global_hook_path()?;
    let rc_path = shell_rc_path()?;
    let wired = fs::read_to_string(&rc_path)
        .unwrap_or_default()
        .contains(RC_MARKER);

    println!("global recording: {}", if enabled { "ON" } else { "OFF" });
    println!(
        "wired into {}: {}",
        rc_path.display(),
        if wired { "yes" } else { "no" }
    );
    println!(
        "hook file: {}",
        if hook_path.exists() {
            hook_path.display().to_string()
        } else {
            "(not installed yet)".to_string()
        }
    );
    if !wired {
        println!("run `mw global on` to set it up.");
    }
    Ok(())
}

fn show_session(args: &[String]) -> Result<(), String> {
    let id: i64 = match args.first() {
        Some(value) => value
            .parse()
            .map_err(|_| format!("invalid session id {value:?}; usage: mw show <id>"))?,
        None => return Err("usage: mw show <id>".to_string()),
    };

    let conn = memorywhale_cli::storage::open()?;

    let row = conn.query_row(
        "SELECT started_at, cwd, notes, transcript FROM sessions WHERE id = ?1",
        params![id],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        },
    );

    match row {
        Ok((started_at, cwd, notes, transcript)) => {
            println!("=== session #{id} ===");
            println!("started: {started_at}");
            if let Some(cwd) = cwd {
                println!("cwd:     {cwd}");
            }
            if !notes.is_empty() {
                println!("notes:   {notes}");
            }
            println!("----------------------------------------");
            print!("{transcript}");
            if !transcript.ends_with('\n') {
                println!();
            }
            Ok(())
        }
        Err(rusqlite::Error::QueryReturnedNoRows) => Err(format!(
            "no session #{id}; run `mw list` to see recorded sessions"
        )),
        Err(err) => Err(format!("failed to read session: {err}")),
    }
}

fn list_sessions(args: &[String]) -> Result<(), String> {
    let (scope, rest) = Scope::take(args)?;
    if let Some(other) = rest.first() {
        return Err(format!("unexpected argument {other:?}; run mw --help"));
    }
    let conn = open_session_db()?;
    let since = scope.cutoff(Utc::now()).map(|c| c.to_rfc3339());

    let mut stmt = conn
        .prepare(
            "SELECT id, started_at, byte_count, notes FROM sessions
             WHERE (?1 IS NULL OR project = ?1)
               AND (?2 IS NULL OR machine = ?2)
               AND (?3 IS NULL OR started_at >= ?3)
             ORDER BY id",
        )
        .map_err(|err| format!("failed to query sessions: {err}"))?;
    let rows = stmt
        .query_map(
            params![
                scope.project.as_deref(),
                scope.machine.as_deref(),
                since.as_deref()
            ],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        )
        .map_err(|err| format!("failed to read sessions: {err}"))?;

    let mut count = 0;
    for row in rows {
        let (id, started_at, byte_count, notes) = row.map_err(|err| format!("row error: {err}"))?;
        println!("#{id}\t{started_at}\t{byte_count} bytes\t{notes}");
        count += 1;
    }
    if count == 0 {
        println!("no sessions recorded yet; run `mw` to record one");
    }
    Ok(())
}

/// Print an evidence-only, chronological view of records explicitly tagged for
/// a project. This deliberately does not connect events or suggest causality.
fn project_timeline(args: &[String]) -> Result<(), String> {
    let mut project = None;
    let mut after = None;
    let mut before = None;
    let mut event_type = None;
    let mut limit = 100usize;
    let mut iter = args.iter();
    fn next_value<'a>(
        iter: &mut std::slice::Iter<'a, String>,
        name: &str,
    ) -> Result<&'a String, String> {
        iter.next()
            .ok_or_else(|| format!("{name} requires a value"))
    }
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--project" => project = Some(next_value(&mut iter, "--project")?.to_string()),
            "--after" => after = Some(next_value(&mut iter, "--after")?.to_string()),
            "--before" => before = Some(next_value(&mut iter, "--before")?.to_string()),
            "--type" => event_type = Some(next_value(&mut iter, "--type")?.to_string()),
            "--limit" => { limit = next_value(&mut iter, "--limit")?.parse().map_err(|_| "--limit must be a positive integer".to_string())?; if limit == 0 { return Err("--limit must be a positive integer".into()); } },
            other => return Err(format!("unexpected argument {other:?}; usage: mw timeline --project PROJECT [--after DATE] [--before DATE] [--type session|command] [--limit N]")),
        }
    }
    let project = project.ok_or_else(|| {
        "mw timeline requires --project PROJECT (scope is never implicit)".to_string()
    })?;
    if let Some(kind) = &event_type {
        if !matches!(kind.as_str(), "session" | "command") {
            return Err("--type must be session or command".into());
        }
    }
    let conn = memorywhale_cli::storage::open_read_only_snapshot(&database_path()?)?;
    let after = after
        .as_deref()
        .map(|v| memorywhale_cli::parse_filter_day("after", v).map(|d| d.to_rfc3339()))
        .transpose()?;
    let before = before
        .as_deref()
        .map(|v| {
            // Parse with the user-facing label, then use midnight of the
            // following day as an exclusive bound (including fractional
            // timestamps throughout the requested day).
            memorywhale_cli::parse_filter_day("before", v).map(|d| {
                (d.date_naive() + chrono::Days::new(1))
                    .and_hms_opt(0, 0, 0)
                    .expect("midnight is always valid")
                    .and_utc()
                    .to_rfc3339()
            })
        })
        .transpose()?;
    let mut events: Vec<(String, String, String)> = Vec::new();
    if event_type.as_deref().is_none_or(|k| k == "session") {
        let mut stmt = conn.prepare("SELECT id, started_at, status, notes FROM sessions WHERE project = ?1 AND (?2 IS NULL OR started_at >= ?2) AND (?3 IS NULL OR started_at < ?3)").map_err(|e| format!("failed to query sessions: {e}"))?;
        for row in stmt
            .query_map(params![project, after, before], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| format!("failed to read sessions: {e}"))?
        {
            let (id, at, status, notes) = row.map_err(|e| e.to_string())?;
            events.push((
                at,
                "session".into(),
                format!("#{id} status={status} {notes}"),
            ));
        }
    }
    if event_type.as_deref().is_none_or(|k| k == "command") {
        let tag = format!("project:{project}");
        let mut stmt = conn.prepare("SELECT id, created_at, command, exit_code, notes FROM command_runs WHERE instr(notes, ?1) > 0 AND (?2 IS NULL OR created_at >= ?2) AND (?3 IS NULL OR created_at < ?3) ORDER BY created_at, id LIMIT ?4").map_err(|e| format!("failed to query commands: {e}"))?;
        for row in stmt
            .query_map(params![tag, after, before, limit as i64], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })
            .map_err(|e| format!("failed to read commands: {e}"))?
        {
            let (id, at, command, exit, notes) = row.map_err(|e| e.to_string())?;
            if memorywhale_cli::project_of(&notes).as_deref() != Some(project.as_str()) {
                continue;
            }
            events.push((
                at,
                "command".into(),
                format!("#{id} exit={:?} {command}", exit),
            ));
        }
    }
    events.sort_by(|a, b| a.0.cmp(&b.0));
    for (at, kind, detail) in events.into_iter().take(limit) {
        println!("{at}\t{kind}\t{detail}");
    }
    Ok(())
}

/// Strip terminal escape sequences and control characters so the stored
/// transcript is searchable plain text. The raw file is kept on disk untouched.
fn clean_transcript(input: &str) -> String {
    // OSC sequences: ESC ] ... BEL  (or ESC \)
    let osc = Regex::new(r"\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)").unwrap();
    // CSI / other ESC-introduced sequences.
    let csi = Regex::new(r"\x1b[@-Z\\-_]|\x1b\[[0-?]*[ -/]*[@-~]").unwrap();
    // Carriage returns (script logs are full of them) and stray control chars.
    let ctrl = Regex::new(r"[\x00-\x08\x0b\x0c\x0e-\x1f\x7f]").unwrap();

    let input = memorywhale_cli::pty_line_moves(input);
    let s = osc.replace_all(&input, "");
    let s = csi.replace_all(&s, "");
    let s = s.replace('\r', "");
    let cleaned = ctrl.replace_all(&s, "").into_owned();
    // Scrub secrets before the transcript is stored (env dumps, pasted tokens).
    memorywhale_cli::sanitize_capture(&cleaned)
}

/// Write a clean, standalone copy of the store to `path` (`VACUUM INTO`, which
/// folds in the write-ahead log), safe while another process is writing.
fn snapshot_to(path: &str) -> Result<(), String> {
    if std::path::Path::new(path).exists() {
        return Err(format!("{path} already exists; choose a new file"));
    }
    let conn = open_session_db()?;
    conn.execute("VACUUM INTO ?1", params![path])
        .map_err(|err| format!("failed to snapshot database: {err}"))?;
    Ok(())
}

/// `mw snapshot <file>`: what `mw pull` asks the other machine to run, so it
/// never copies a store file that is being written.
fn snapshot_cmd(args: &[String]) -> Result<(), String> {
    if let [path, selector] = args {
        return transfer::snapshot(path, transfer::project(selector)?);
    }
    let [path] = args else {
        return Err("usage: mw snapshot <file> [project:NAME]".to_string());
    };
    snapshot_to(path)?;
    println!("mw: wrote a snapshot of this store to {path}");
    Ok(())
}

/// `(major, minor, patch)` from `mw 0.33.0` or `0.33.0`.
fn version_triple(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text
        .trim()
        .trim_start_matches("mw")
        .trim()
        .splitn(3, '.')
        .map(|part| part.parse::<u64>().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

/// Run `command` on `host` in a login shell, so `~/.local/bin` (where the
/// installer puts `mw`) is on `PATH`. `None` when ssh could not start.
fn on_host(host: &str, command: &str) -> Option<std::process::Output> {
    Command::new("ssh")
        .arg(host)
        .arg(format!("sh -lc '{command}'"))
        .output()
        .ok()
}

/// `text` as one word of a POSIX shell command: wrapped in single quotes, with
/// each single quote inside it closed, escaped, and reopened. Nothing in the
/// result is expanded or run by the shell that reads it.
fn sh_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// `ssh` and `scp` read a host that starts with `-` as an option, so refuse it
/// before either is started.
fn require_ssh_host(host: &str, command: &str, usage: &str) -> Result<(), String> {
    if host.is_empty() || host.starts_with('-') {
        return Err(format!(
            "{command} needs an SSH host, not {host:?}: {usage}"
        ));
    }
    Ok(())
}

/// `mw search --on <host> ...`: run the search on another machine over SSH and
/// print what it found. Nothing is copied either way and this machine's store
/// is not opened.
fn search_on_host(host: &str, args: &[String]) -> Result<(), String> {
    require_ssh_host(host, "--on", "mw search --on <ssh-host> <text>")?;
    if args.is_empty() {
        return Err("usage: mw search --on <ssh-host> <text> [the usual search options]".into());
    }
    // Every word is quoted for the other machine's shell, and the whole command
    // once more for the login shell that runs it, so no part of a query can run
    // as a command there.
    let words: Vec<String> = args.iter().map(|arg| sh_quote(arg)).collect();
    // A login shell may print a banner first; the marker says where ours starts.
    const MARKER: &str = "__memorywhale_search_on__";
    let remote = format!(
        "echo {MARKER}; mw --version && mw search {}",
        words.join(" ")
    );
    let out = Command::new("ssh")
        .arg(host)
        .arg(format!("sh -lc {}", sh_quote(&remote)))
        .output()
        .map_err(|err| format!("failed to run ssh (is it installed?): {err}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let Some((_, answer)) = stdout.split_once(&format!("{MARKER}\n")) else {
        eprint!("{stderr}");
        return Err(format!(
            "could not search on {host}: ssh did not reach it or could not run a command there. Nothing was copied."
        ));
    };
    let (first, results) = answer.split_once('\n').unwrap_or((answer, ""));
    let ours = env!("CARGO_PKG_VERSION");
    let Some(theirs) = version_triple(first) else {
        eprint!("{stderr}");
        return Err(format!(
            "could not search on {host}: `mw --version` did not answer there. Either `mw` is not on its PATH or it is too old to say. Nothing was copied."
        ));
    };
    if Some(theirs) < version_triple(ours) {
        eprintln!(
            "mw: {host} runs {} and this machine runs mw {ours}; an older MemoryWhale may not know every search option.",
            first.trim()
        );
    }
    println!("mw: results from {host} ({}):", first.trim());
    print!("{results}");
    eprint!("{stderr}");
    if !out.status.success() {
        return Err(format!("the search on {host} failed"));
    }
    Ok(())
}

/// Send this machine's memory to a teammate: make a clean DB snapshot, scp it
/// over, and run `mw import` on the far side. Uses ssh/scp you already have —
/// no server, nothing uploaded to a third party.
fn push_memory(args: &[String]) -> Result<(), String> {
    let host = args.first().ok_or_else(|| {
        "usage: mw push <ssh-host> [project:NAME] [--dry-run]  (e.g. mw push jetson)".to_string()
    })?;
    require_ssh_host(
        host,
        "mw push",
        "mw push <ssh-host> [project:NAME] [--dry-run]",
    )?;

    let (args, preview) = match args.split_last() {
        Some((flag, rest)) if flag == "--dry-run" => (rest, true),
        _ => (args, false),
    };
    let project = match args {
        [_] => None,
        [_, selector] => Some(transfer::project(selector)?),
        _ => return Err("usage: mw push <ssh-host> [project:NAME] [--dry-run]".into()),
    };
    if preview {
        return transfer::preview(project);
    }
    // An older `mw` cannot read a newer store, and would fail halfway with an
    // error about a column. Ask first.
    let ours = env!("CARGO_PKG_VERSION");
    let theirs = on_host(host, "mw --version")
        .filter(|out| out.status.success())
        // A login shell may print a banner first; the version is the last line.
        .map(|out| {
            let text = String::from_utf8_lossy(&out.stdout);
            text.lines().last().unwrap_or("").trim().to_string()
        });
    match theirs.as_deref().map(|text| (text, version_triple(text))) {
        Some((_, Some(theirs))) if Some(theirs) >= version_triple(ours) => {}
        Some((text, Some(_))) => {
            return Err(format!(
                "{host} runs {text} and this machine runs mw {ours}. An older MemoryWhale cannot read a newer store; upgrade {host} first, then push again. Nothing was sent."
            ));
        }
        _ => {
            return Err(format!(
                "could not read the MemoryWhale version on {host}: `mw --version` did not answer there. Either `mw` is not on its PATH or it is too old to say. This machine runs mw {ours}; install the same version or newer on {host}. Nothing was sent."
            ));
        }
    }

    let stamp = getrandom::u64().map_err(|e| e.to_string())?;
    let snapshot = std::env::temp_dir().join(format!("mw-push-{stamp}.sqlite3"));
    let snapshot_str = snapshot
        .to_str()
        .ok_or_else(|| "temp path is not valid UTF-8".to_string())?;
    if let Some(name) = project {
        transfer::snapshot(snapshot_str, name)?;
    } else {
        snapshot_to(snapshot_str)?;
    }
    let _cleanup = transfer::Temporary(snapshot.clone());
    println!(
        "mw: sending {}: {}",
        project.unwrap_or("whole store"),
        transfer::counts(snapshot_str)?
    );

    let remote_path = format!("/tmp/mw-push-{stamp}.sqlite3");
    println!("mw: copying snapshot to {host}:{remote_path} …");
    let scp = Command::new("scp")
        .arg(snapshot_str)
        .arg(format!("{host}:{remote_path}"))
        .status()
        .map_err(|err| format!("failed to run scp (is it installed?): {err}"))?;
    let _ = fs::remove_file(&snapshot);
    if !scp.success() {
        return Err(format!("scp to {host} failed"));
    }

    println!("mw: running `mw import` on {host} …");
    let ssh = Command::new("ssh")
        .arg(host)
        // Login shell so ~/.local/bin (where the installer puts mw) is on PATH.
        .arg(format!(
            "sh -lc 'mw import {remote_path}; status=$?; rm -f {remote_path}; exit $status'"
        ))
        .status()
        .map_err(|err| format!("failed to run ssh: {err}"))?;
    if !ssh.success() {
        return Err(format!("remote import on {host} failed"));
    }
    println!("mw: pushed memory to {host}.");
    Ok(())
}

/// Pull a teammate's (or your other machine's) memory over SSH and merge it in.
/// The other machine writes a clean snapshot of its own store, which is what
/// gets copied: a store file copied while it is being written can arrive
/// damaged. With an explicit path, that file is copied as it is.
fn pull_memory(args: &[String]) -> Result<(), String> {
    let host = args
        .first()
        .ok_or_else(|| "usage: mw pull <ssh-host> [project:NAME|remote-db-path]".to_string())?;
    require_ssh_host(
        host,
        "mw pull",
        "mw pull <ssh-host> [project:NAME|remote-db-path]",
    )?;

    let stamp = getrandom::u64().map_err(|e| e.to_string())?;
    let local = std::env::temp_dir().join(format!("mw-pull-{stamp}.sqlite3"));
    let local_str = local
        .to_str()
        .ok_or_else(|| "temp path is not valid UTF-8".to_string())?;

    if args.len() > 2 {
        return Err("usage: mw pull <ssh-host> [project:NAME|remote-db-path]".into());
    }
    let selector = args.get(1).filter(|s| s.starts_with("project:"));
    let suffix = match selector {
        Some(s) => format!(" project:{}", transfer::project(s)?),
        None => String::new(),
    };
    let _cleanup = transfer::Temporary(local.clone());
    let (remote, snapshot) = match args.get(1).filter(|_| selector.is_none()) {
        Some(path) => {
            eprintln!(
                "mw: copying {host}:{path} as it is. If MemoryWhale is writing to it right now the copy can be damaged; leave the path out to have {host} take a snapshot first."
            );
            (path.clone(), false)
        }
        None => {
            let remote = format!("/tmp/mw-pull-{stamp}.sqlite3");
            println!("mw: asking {host} for a snapshot of its store …");
            let made = on_host(host, &format!("mw snapshot {remote}{suffix}"));
            if selector.is_some() && !made.as_ref().is_some_and(|out| out.status.success()) {
                return Err("project snapshot failed. Upgrade the remote mw and check the project name; nothing copied.".into());
            }
            if !made.is_some_and(|out| out.status.success()) {
                return Err(format!(
                    "{host} could not make a snapshot: `mw snapshot` failed or is missing there. Upgrade MemoryWhale on {host}, or name its store file to copy that as it is: mw pull {host} <path-to-its-memorywhale.sqlite3>"
                ));
            }
            (remote, true)
        }
    };

    println!("mw: copying {host}:{remote} …");
    let scp = Command::new("scp")
        .arg(format!("{host}:{remote}"))
        .arg(local_str)
        .status()
        .map_err(|err| format!("failed to run scp (is it installed?): {err}"));
    if snapshot {
        let _ = on_host(host, &format!("rm -f {remote}"));
    }
    if !scp?.success() {
        return Err(format!("scp from {host} failed"));
    }

    let result = import_sqlite(&local);
    let _ = fs::remove_file(&local);
    result
}

/// Merge another machine's exported memory (a bundle dir or a raw .sqlite3)
/// into the local database, skipping rows that are already present.
fn import_memory(args: &[String]) -> Result<(), String> {
    let checkpoint = args.iter().any(|arg| arg == "--checkpoint");
    let filtered: Vec<_> = args
        .iter()
        .filter(|arg| arg.as_str() != "--checkpoint")
        .cloned()
        .collect();
    let args = filtered.as_slice();
    const USAGE: &str =
        "usage: mw import <bundle-dir|memorywhale.sqlite3> [--checkpoint] | mw import --shell-history [FILE] [--limit N] [--checkpoint]";
    if args.first().is_some_and(|arg| arg == "--shell-history") {
        let (mut file, mut limit) = (None, 5000);
        let mut rest = args[1..].iter();
        while let Some(arg) = rest.next() {
            if arg == "--limit" {
                limit = rest
                    .next()
                    .and_then(|n| n.parse().ok())
                    .ok_or_else(|| USAGE.to_string())?;
            } else if file.is_none() && !arg.starts_with('-') {
                file = Some(PathBuf::from(arg));
            } else {
                return Err(USAGE.to_string());
            }
        }
        let file = file.or_else(default_shell_history).ok_or_else(|| {
            "no shell history found (zsh, bash or PowerShell PSReadLine); pass the file to import"
                .to_string()
        })?;
        if checkpoint {
            before_import()?;
        }
        return import_shell_history(&file, limit);
    }
    let raw = args.first().ok_or_else(|| USAGE.to_string())?;
    let path = PathBuf::from(raw);
    let src = if path.is_dir() {
        path.join("memorywhale.sqlite3")
    } else {
        path
    };
    if !src.exists() {
        return Err(format!("no SQLite database found at {}", src.display()));
    }
    if args.len() != 1 {
        return Err(USAGE.into());
    }
    if checkpoint {
        before_import()?;
    }
    import_sqlite(&src)
}

fn before_import() -> Result<(), String> {
    let db = database_path()?;
    if !db.try_exists().map_err(|e| e.to_string())? {
        return Err("No store to checkpoint. For a first import, omit --checkpoint.".into());
    }
    let name = format!(
        "before-import-{}-{:016x}",
        Utc::now().format("%Y%m%d-%H%M%S"),
        getrandom::u64().map_err(|e| e.to_string())?
    );
    memorywhale_cli::checkpoint::run(&db, &["create".into(), name])
}

const PLAYBOOK_USAGE: &str =
    "usage: mw playbook [--repo DIR] [--limit N] [--max-chars N] [--explain|--json|--into FILE]";

/// `mw playbook`: the lessons saved for one repository as a short block, for
/// an agent to read before it starts work (see `memorywhale_cli::playbook`).
/// It changes nothing in the store. `--into FILE` keeps the block current in
/// a file the person also writes in, and touches nothing else in it.
fn playbook_cmd(args: &[String]) -> Result<(), String> {
    use memorywhale_cli::playbook::{self, Limits};
    let (mut dir, mut limits, mut explain, mut json) = (None, Limits::default(), false, false);
    let mut into = None;
    let number = |flag: &str, value: Option<&String>| -> Result<usize, String> {
        value
            .and_then(|value| value.parse().ok())
            .filter(|&value| value >= 1)
            .ok_or_else(|| format!("{flag} needs a whole number of at least 1\n{PLAYBOOK_USAGE}"))
    };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--repo" => {
                dir = Some(
                    rest.next()
                        .ok_or_else(|| format!("--repo needs a directory\n{PLAYBOOK_USAGE}"))?
                        .clone(),
                )
            }
            "--limit" => limits.lessons = number("--limit", rest.next())?,
            "--max-chars" => limits.chars = number("--max-chars", rest.next())?,
            "--explain" => explain = true,
            "--json" => json = true,
            "--into" => {
                into = Some(
                    rest.next()
                        .ok_or_else(|| format!("--into needs a file\n{PLAYBOOK_USAGE}"))?
                        .clone(),
                )
            }
            "--help" | "-h" => {
                println!("{PLAYBOOK_USAGE}");
                return Ok(());
            }
            other => return Err(format!("unknown argument {other:?}\n{PLAYBOOK_USAGE}")),
        }
    }
    if explain && json {
        return Err(format!(
            "--explain and --json are two ways to read the same thing; use one\n{PLAYBOOK_USAGE}"
        ));
    }
    if into.is_some() && (explain || json) {
        return Err(format!(
            "--into writes the block into a file; use it without --explain or --json\n{PLAYBOOK_USAGE}"
        ));
    }
    let dir = match dir {
        Some(dir) => dir,
        None => env::current_dir()
            .map_err(|e| format!("no current directory: {e}"))?
            .to_string_lossy()
            .into_owned(),
    };
    let repo = memorywhale_cli::repository::discover(&dir)
        .ok_or_else(|| format!("{dir} is not inside a git repository; name one with --repo DIR"))?;
    let conn = open_session_db()?;
    let found = playbook::assemble(&conn, &repo, limits)?;
    if json {
        let value = playbook::to_json(&found, &repo, limits);
        println!(
            "{}",
            serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?
        );
    } else if explain {
        print!("{}", playbook::explain(&found, &repo));
    } else {
        match &into {
            Some(file) => playbook_into(file, &found)?,
            None => print!("{}", playbook::render(&found)),
        }
        // On stderr, so the block can be piped into a file as it is.
        if !found.left_out.is_empty() {
            eprintln!(
                "mw: {} lesson(s) left out; `mw playbook --explain` says why.",
                found.left_out.len()
            );
        }
    }
    Ok(())
}

/// Put the playbook block in `file`, replacing the one a previous run left.
/// A file that cannot be read as text is never overwritten.
fn playbook_into(file: &str, found: &memorywhale_cli::playbook::Playbook) -> Result<(), String> {
    let path = Path::new(file);
    if path.is_dir() {
        return Err(format!(
            "{file} is a directory; name a file, such as ./AGENTS.md"
        ));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && matches!(parent.try_exists(), Ok(false)) {
            return Err(format!(
                "the folder {} does not exist; create it first",
                parent.display()
            ));
        }
    }
    let existing = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("cannot read {file}, so it was left alone: {e}")),
    };
    let written = memorywhale_cli::playbook::into_document(&existing, found)
        .map_err(|why| format!("{file} was left alone: {why}"))?;
    match written {
        Some(text) => {
            fs::write(file, text).map_err(|e| format!("failed to write {file}: {e}"))?;
            println!(
                "mw: wrote the playbook block in {file} ({} lesson(s)); the rest of the file is unchanged. Read it before you commit the file.",
                found.lessons.len()
            );
        }
        None if found.lessons.is_empty() => {
            println!("mw: no lessons saved for this repository yet; {file} was left alone.")
        }
        None => println!("mw: the playbook block in {file} is already current."),
    }
    Ok(())
}

const KNOWLEDGE_USAGE: &str = "usage: mw knowledge import [--dry-run] [PATH...] | pending | approve <id...|all> | keep <id...|all> | reject <id...|all> | add <text> [--kind K] [--project P] [--private] | list | search <words> [--project P] [--private] | export [--project P] [--client NAME] [--into FILE] [--private] | rm <id> | doctor";

/// `mw knowledge ...`: the opt-in, reviewed knowledge memory (see
/// `memorywhale_cli::knowledge`). Nothing here reads or writes debugging
/// memory.
fn knowledge_cmd(args: &[String]) -> Result<(), String> {
    use memorywhale_cli::knowledge::{self, Access, Decision};
    let gate = memorywhale_cli::capture_rule_for(None);
    if !gate.mode.stores_anything() {
        return Err(format!(
            "capture is off ({}); knowledge is unavailable",
            gate.source
        ));
    }
    // Select the disposable store before parsing other flags so a missing
    // option value cannot accidentally turn a preview into a real import.
    let dry_run = args.first().is_some_and(|cmd| cmd == "import")
        && args.iter().any(|arg| arg == "--dry-run");
    // `--flag value` and bare `--flag` options, pulled out of the words.
    let mut words: Vec<&str> = Vec::new();
    let (mut kind, mut project, mut client, mut into, mut private) =
        (None, None, None, None, false);
    let mut rest = args.iter().skip(1);
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--dry-run" if dry_run => continue,
            "--checkpoint" if args[0] == "import" => continue,
            "--private" => private = true,
            "--kind" => kind = rest.next().map(String::as_str),
            "--project" => project = rest.next().map(String::as_str),
            "--client" => client = rest.next().map(String::as_str),
            "--into" => into = rest.next().map(String::as_str),
            word => words.push(word),
        }
    }
    if !dry_run
        && args.first().is_some_and(|s| s == "import")
        && args.iter().any(|s| s == "--checkpoint")
    {
        before_import()?;
    }
    let conn = if dry_run {
        knowledge::preview_store(&database_path()?)?
    } else {
        open_session_db()?
    };
    let access = Access {
        project,
        include_private: private,
    };
    let show = |memories: &[knowledge::Memory]| {
        for m in memories {
            let when = m.captured_at.as_deref().unwrap_or(&m.created_at);
            println!(
                "#{}  {}  {}  from {} {}{}\n    {}",
                m.id,
                m.kind,
                if m.sensitivity == "sensitive" && m.status == "approved" {
                    "private"
                } else {
                    m.status.as_str()
                },
                m.platform,
                when.get(..10).unwrap_or(when),
                m.project
                    .as_deref()
                    .map(|p| format!("  project {p}"))
                    .unwrap_or_default(),
                memorywhale_cli::redact(&m.text)
            );
        }
    };
    match args.first().map(String::as_str) {
        Some("import") => {
            let home = memorywhale_cli::home_dir().ok_or("could not resolve home directory")?;
            let paths: Vec<PathBuf> = if words.is_empty() {
                knowledge::discover(&home)
            } else {
                words.iter().map(PathBuf::from).collect()
            };
            if let Some(missing) = paths.iter().find(|path| !path.exists()) {
                return Err(format!("no file or folder at {}", missing.display()));
            }
            let mut report = knowledge::ImportReport::default();
            conn.execute_batch("BEGIN")
                .map_err(|e| format!("failed to start import: {e}"))?;
            knowledge::import_paths(&conn, &paths, &mut report)?;
            conn.execute_batch("COMMIT")
                .map_err(|e| format!("failed to finish import: {e}"))?;
            println!(
                "mw: read {} conversation file(s) holding {} message(s) you wrote.",
                report.files, report.messages
            );
            let per: Vec<String> = report
                .proposed
                .iter()
                .map(|(platform, n)| format!("{platform} {n}"))
                .collect();
            println!(
                "    {} new statement(s) {}{}.",
                report.proposed_total(),
                if dry_run {
                    "would enter review"
                } else {
                    "are waiting for review"
                },
                if per.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", per.join(", "))
                }
            );
            println!(
                "    {} already known; {} skipped as secret-shaped; {} file(s) unreadable.",
                report.already_known, report.skipped_secret, report.unreadable
            );
            if dry_run {
                println!("    Dry run only. Nothing was saved.");
                return Ok(());
            }
            if words.is_empty() && !paths.iter().any(|path| knowledge::is_chat_export(path)) {
                println!(
                    "    No ChatGPT or Claude chat export was found in {}.\n    \
                     ChatGPT: Settings, Data controls, Export data. Claude: Settings, Privacy, \
                     Export data.\n    Save the download there and run this again.",
                    home.join("Downloads").display()
                );
            }
            println!("    Nothing is used until you approve it: mw knowledge pending");
        }
        Some("pending") => {
            let pending = knowledge::list(&conn, "proposed", 500)?;
            if pending.is_empty() {
                println!("mw: no statements are waiting for review.");
            } else {
                show(&pending);
                println!("\nmw knowledge approve <id...|all>   use it; agents may be shown it");
                println!("mw knowledge keep <id...|all>      use it, but keep it private");
                println!("mw knowledge reject <id...|all>    do not use it or propose it again");
            }
        }
        Some(verb @ ("approve" | "keep" | "reject")) if !words.is_empty() => {
            let decision = match verb {
                "approve" => Decision::Approve,
                "keep" => Decision::Keep,
                _ => Decision::Reject,
            };
            let ids: Vec<i64> = if words == ["all"] {
                knowledge::list(&conn, "proposed", 100_000)?
                    .iter()
                    .map(|m| m.id)
                    .collect()
            } else {
                words
                    .iter()
                    .map(|word| word.parse().map_err(|_| format!("invalid id {word:?}")))
                    .collect::<Result<_, _>>()?
            };
            for id in &ids {
                knowledge::decide(&conn, *id, decision)?;
            }
            println!("mw: {verb}: {} statement(s).", ids.len());
        }
        Some("add") if !words.is_empty() => {
            let kind = match kind.unwrap_or("preference") {
                "preference" => "preference",
                "profile" => "profile",
                "project" => "project",
                "decision" => "decision",
                "workflow" => "workflow",
                other => {
                    return Err(format!(
                    "unknown kind {other:?}; use preference, profile, project, decision, or workflow"
                ))
                }
            };
            let id = knowledge::add(&conn, &words.join(" "), kind, project, private)?;
            println!(
                "mw: knowledge #{id} saved{}.",
                if private { " (private)" } else { "" }
            );
        }
        Some("list") => {
            let approved = knowledge::list(&conn, "approved", 500)?;
            if approved.is_empty() {
                println!("mw: nothing approved yet; see `mw knowledge pending`.");
            }
            show(&approved);
        }
        Some("search") => show(&knowledge::readable(&conn, access, &words.join(" "), 50)?),
        Some("export") => {
            let pack = knowledge::context_pack(&conn, access, client.unwrap_or("export"))?;
            match into {
                // Only the generated block changes; the rest of the file is
                // the person's own and is written back untouched.
                Some(file) => {
                    // A file that cannot be read as text is never replaced
                    // by the block alone.
                    let existing = match fs::read_to_string(file) {
                        Ok(text) => text,
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                        Err(e) => {
                            return Err(format!("cannot read {file}, so it was left alone: {e}"))
                        }
                    };
                    let written = knowledge::pack_into(&existing, &pack)
                        .map_err(|why| format!("{file} was left alone: {why}"))?;
                    fs::write(file, written).map_err(|e| format!("failed to write {file}: {e}"))?;
                    println!("mw: wrote the knowledge block in {file}; the rest of the file is unchanged.");
                }
                None => print!("{pack}"),
            }
        }
        Some("rm") if words.len() == 1 => {
            let id: i64 = words[0]
                .parse()
                .map_err(|_| format!("invalid id {:?}", words[0]))?;
            knowledge::delete(&conn, id)?;
            println!("mw: knowledge #{id} deleted.");
        }
        Some("doctor") => {
            let counts = knowledge::counts(&conn)?;
            if counts.is_empty() {
                println!("knowledge: empty; `mw knowledge import` proposes statements from your conversations");
            }
            for (status, n) in counts {
                println!("knowledge: {n} {status}");
            }
            println!(
                "limits: project and private limits decide what a configured client is shown.\n        \
                 They are not a security boundary: any program running as you can read the store file."
            );
        }
        _ => return Err(KNOWLEDGE_USAGE.to_string()),
    }
    Ok(())
}

/// This user's shell history file: `$HISTFILE` when exported, else the file
/// of the login shell, else whichever of zsh's and bash's exists.
fn default_shell_history() -> Option<PathBuf> {
    let home = memorywhale_cli::home_dir()?;
    let (zsh, bash) = (home.join(".zsh_history"), home.join(".bash_history"));
    let by_shell = if env::var("SHELL").is_ok_and(|shell| shell.ends_with("bash")) {
        [bash, zsh]
    } else {
        [zsh, bash]
    };
    env::var_os("HISTFILE")
        .map(PathBuf::from)
        .into_iter()
        .chain(by_shell)
        .chain(powershell_history())
        .find(|path| path.is_file())
}

/// PSReadLine's history file, which both Windows PowerShell and PowerShell 7
/// on Windows write: %APPDATA%\Microsoft\Windows\PowerShell\PSReadLine.
/// Unix PowerShell keeps it under ~/.local/share/powershell/PSReadLine.
fn powershell_history() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        env::var_os("APPDATA")
            .map(PathBuf::from)?
            .join("Microsoft")
            .join("Windows")
            .join("PowerShell")
    } else {
        memorywhale_cli::home_dir()?
            .join(".local")
            .join("share")
            .join("powershell")
    };
    Some(base.join("PSReadLine").join("ConsoleHost_history.txt"))
}

/// `mw import --shell-history`: add the newest `limit` commands of `file` to
/// the store (see `memorywhale_cli::import_shell_history`).
fn import_shell_history(file: &std::path::Path, limit: usize) -> Result<(), String> {
    let gate = memorywhale_cli::capture_rule_for(None);
    if !gate.mode.stores_anything() {
        return Err(format!(
            "capture is off ({}); nothing imported",
            gate.source
        ));
    }
    // zsh writes non-ASCII bytes in its own encoding; keep the rest.
    let bytes = fs::read(file).map_err(|e| format!("failed to read {}: {e}", file.display()))?;
    let at = fs::metadata(file)
        .and_then(|meta| meta.modified())
        .map(chrono::DateTime::<chrono::Utc>::from)
        .unwrap_or_else(|_| chrono::Utc::now());
    let conn = open_session_db()?;
    let (added, present) = memorywhale_cli::import_shell_history(
        &conn,
        &String::from_utf8_lossy(&bytes),
        &at.to_rfc3339(),
        limit,
    )?;
    println!(
        "mw: imported {added} command(s) from {} ({present} already there).",
        file.display()
    );
    println!(
        "    Commands and their times only: shell history has no output or exit codes. \
         Secrets are masked, and nothing leaves this machine. Try `mw search <word>`."
    );
    Ok(())
}

/// Attach a source SQLite database and merge its command runs, sessions,
/// bookmarks, and decided knowledge statements into the local database
/// (skipping duplicates). Shared by `mw import` and `mw pull`.
fn import_sqlite(src: &std::path::Path) -> Result<(), String> {
    let src_str = src
        .to_str()
        .ok_or_else(|| "import path is not valid UTF-8".to_string())?;

    let conn = open_session_db()?;
    conn.execute("ATTACH DATABASE ?1 AS src", params![src_str])
        .map_err(|err| format!("failed to attach {src_str}: {err}"))?;

    // A store from a newer MemoryWhale can hold columns and meanings this
    // binary does not know. Reading it as if it did would merge it wrongly.
    let theirs: i64 = conn
        .query_row("PRAGMA src.user_version", [], |row| row.get(0))
        .unwrap_or(0);
    if theirs > memorywhale_cli::LATEST_SCHEMA_VERSION {
        return Err(format!(
            "{src_str} was written by a newer MemoryWhale (store format {theirs}; this mw {} reads up to {}). Upgrade this machine first. Nothing was imported.",
            env!("CARGO_PKG_VERSION"),
            memorywhale_cli::LATEST_SCHEMA_VERSION
        ));
    }

    // A DB written by one CLI binary may only have the tables that binary uses.
    let src_has = |table: &str| -> bool {
        conn.query_row(
            "SELECT 1 FROM src.sqlite_master WHERE type='table' AND name=?1",
            params![table],
            |_| Ok(()),
        )
        .is_ok()
    };

    let before_runs: i64 = conn
        .query_row("SELECT COUNT(*) FROM command_runs", [], |r| r.get(0))
        .unwrap_or(0);
    let before_sessions: i64 = conn
        .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
        .unwrap_or(0);

    // Source row id -> destination row id, per memory table, built as rows are
    // inserted (or matched to an existing duplicate). retrieval_feedback and
    // memory_links reference memories by namespaced ids that decode to these
    // per-table row ids, so they can only be remapped after these maps exist.
    use std::collections::HashMap;
    let mut cmd_map: HashMap<i64, i64> = HashMap::new();
    let mut session_map: HashMap<i64, i64> = HashMap::new();
    let mut note_map: HashMap<i64, i64> = HashMap::new();

    // A source DB written by an older `mw` may be missing columns added later
    // (e.g. sessions.status). Select `s.<col>` when present, else a default, so
    // cross-version imports don't fail.
    let sel = |cols: &std::collections::HashSet<String>, col: &str, default: &str| -> String {
        if cols.contains(col) {
            format!("s.{col}")
        } else {
            default.to_string()
        }
    };

    // command_runs: read through Rust so imported text is sanitized before the
    // destination write. SQL-to-SQL copying would bypass the capture policy.
    if src_has("command_runs") {
        let c = src_columns(&conn, "command_runs");
        if c.contains("command") && c.contains("argv_json") && c.contains("created_at") {
            let sql = format!(
                "SELECT s.id, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {} FROM src.command_runs s",
                sel(&c, "command", "''"),
                sel(&c, "argv_json", "'[]'"),
                sel(&c, "cwd", "NULL"),
                sel(&c, "exit_code", "NULL"),
                sel(&c, "stdout", "''"),
                sel(&c, "stderr", "''"),
                sel(&c, "notes", "''"),
                sel(&c, "created_at", "''"),
                sel(&c, "agent", "NULL"),
                sel(&c, "repository_id", "NULL"),
                sel(&c, "repository_name", "NULL"),
                sel(&c, "worktree_root", "NULL")
            );
            type ImportedCommandRun = (
                i64,
                String,
                String,
                Option<String>,
                Option<i64>,
                String,
                String,
                String,
                String,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
            );
            let rows: Vec<ImportedCommandRun> = {
                let mut stmt = conn
                    .prepare(&sql)
                    .map_err(|err| format!("failed to read imported command runs: {err}"))?;
                let mapped = stmt.query_map([], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                        r.get(10)?,
                        r.get(11)?,
                        r.get(12)?,
                    ))
                });
                let rows = mapped
                    .map_err(|err| format!("failed to read imported command runs: {err}"))?
                    .collect::<Result<_, _>>()
                    .map_err(|err| format!("failed to decode imported command runs: {err}"))?;
                rows
            };
            for (
                src_id,
                command,
                argv_json,
                cwd,
                exit_code,
                stdout,
                stderr,
                notes,
                created_at,
                agent,
                repository_id,
                repository_name,
                worktree_root,
            ) in rows
            {
                let command = memorywhale_cli::sanitize_capture(&command);
                // Tolerate malformed argv from older writers instead of
                // aborting the whole merge; sanitize contextually so split
                // `--token SECRET` forms are redacted like live capture.
                let argv: Vec<String> = match serde_json::from_str::<Vec<String>>(&argv_json) {
                    Ok(values) => memorywhale_cli::sanitize_arguments(&values),
                    Err(err) => {
                        eprintln!("mw import: skipping unreadable argv row: {err}");
                        Vec::new()
                    }
                };
                let argv_json = serde_json::to_string(&argv)
                    .map_err(|err| format!("failed to encode imported argv: {err}"))?;
                let stdout = memorywhale_cli::sanitize_capture(&stdout);
                let stderr = memorywhale_cli::sanitize_capture(&stderr);
                let notes = memorywhale_cli::sanitize_capture(&notes);
                // Imported provenance is untrusted data. Keep only identifiers
                // produced by a verified hook boundary; never persist arbitrary
                // source text (which could contain a token or forged identity).
                let agent = agent
                    .as_deref()
                    .and_then(memorywhale_cli::agent_hook::Agent::parse)
                    .map(|agent| agent.as_str().to_string());
                let existing: Option<i64> = conn
                    .query_row(
                        "SELECT id FROM command_runs WHERE command = ?1 AND argv_json = ?2 AND created_at = ?3",
                        params![command, argv_json, created_at],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(|err| format!("failed to look up command run: {err}"))?;
                if let Some(dest_id) = existing {
                    cmd_map.insert(src_id, dest_id);
                } else {
                    conn.execute(
                        "INSERT INTO command_runs
                            (command, argv_json, cwd, exit_code, stdout, stderr, notes, created_at,
                             agent, repository_id, repository_name, worktree_root)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                        params![
                            command,
                            argv_json,
                            cwd,
                            exit_code,
                            stdout,
                            stderr,
                            notes,
                            created_at,
                            agent.as_deref(),
                            repository_id,
                            repository_name,
                            worktree_root
                        ],
                    )
                    .map_err(|err| format!("failed to merge command run: {err}"))?;
                    cmd_map.insert(src_id, conn.last_insert_rowid());
                }
                if existing.is_some() && agent.is_some() {
                    // A legacy duplicate may predate structured provenance.
                    // Fill only NULL so a trusted existing attribution wins.
                    conn.execute(
                        "UPDATE command_runs SET agent = ?1
                         WHERE command = ?2 AND argv_json = ?3 AND created_at = ?4
                           AND agent IS NULL",
                        params![agent.as_deref(), command, argv_json, created_at],
                    )
                    .map_err(|err| format!("failed to merge command provenance: {err}"))?;
                }
            }
        }
    }

    // sessions: skip rows with the same start time and transcript path.
    if src_has("sessions") {
        let c = src_columns(&conn, "sessions");
        if c.contains("started_at") && c.contains("transcript_path") {
            let sql = format!(
                "SELECT s.id, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {}, {} FROM src.sessions s",
                sel(&c, "shell", "''"),
                sel(&c, "cwd", "NULL"),
                sel(&c, "transcript_path", "''"),
                sel(&c, "transcript", "''"),
                sel(&c, "notes", "''"),
                sel(&c, "started_at", "''"),
                sel(&c, "ended_at", "''"),
                sel(&c, "byte_count", "0"),
                sel(&c, "status", "'finished'"),
                sel(&c, "repository_id", "NULL"),
                sel(&c, "repository_name", "NULL"),
                sel(&c, "worktree_root", "NULL"),
                sel(&c, "project", "NULL")
            );
            type ImportedSession = (
                i64,
                String,
                Option<String>,
                String,
                String,
                String,
                String,
                String,
                i64,
                String,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
            );
            let rows: Vec<ImportedSession> = {
                let mut stmt = conn
                    .prepare(&sql)
                    .map_err(|err| format!("failed to read imported sessions: {err}"))?;
                let mapped = stmt.query_map([], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                        r.get(10)?,
                        r.get(11)?,
                        r.get(12)?,
                        r.get(13)?,
                    ))
                });
                let rows = mapped
                    .map_err(|err| format!("failed to read imported sessions: {err}"))?
                    .collect::<Result<_, _>>()
                    .map_err(|err| format!("failed to decode imported sessions: {err}"))?;
                rows
            };
            for (
                src_id,
                shell,
                cwd,
                path,
                transcript,
                notes,
                started,
                ended,
                source_bytes,
                status,
                repository_id,
                repository_name,
                worktree_root,
                project,
            ) in rows
            {
                let transcript = memorywhale_cli::sanitize_capture(&transcript);
                let notes = memorywhale_cli::sanitize_capture(&notes);
                let stored_bytes = if transcript.is_empty() {
                    source_bytes
                } else {
                    transcript.len() as i64
                };
                let existing: Option<i64> = conn
                    .query_row(
                        "SELECT id FROM sessions WHERE started_at = ?1 AND transcript_path = ?2",
                        params![started, path],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(|err| format!("failed to look up session: {err}"))?;
                if let Some(dest_id) = existing {
                    session_map.insert(src_id, dest_id);
                } else {
                    conn.execute(
                        "INSERT INTO sessions
                            (shell, cwd, transcript_path, transcript, notes, started_at, ended_at,
                             byte_count, status, repository_id, repository_name, worktree_root,project)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,?13)",
                        params![
                            shell,
                            cwd,
                            path,
                            transcript,
                            notes,
                            started,
                            ended,
                            stored_bytes,
                            status,
                            repository_id,
                            repository_name,
                            worktree_root,
                            project.map(|p| memorywhale_cli::sanitize_capture(&p))
                                .or_else(|| memorywhale_cli::project_of(&notes))
                        ],
                    )
                    .map_err(|err| format!("failed to merge session: {err}"))?;
                    session_map.insert(src_id, conn.last_insert_rowid());
                }
            }
        }
    }

    // bookmarks: skip same label + timestamp.
    if src_has("bookmarks") {
        let c = src_columns(&conn, "bookmarks");
        let sql = format!(
            "SELECT s.id, {}, {}, {} FROM src.bookmarks s",
            sel(&c, "label", "''"),
            sel(&c, "cwd", "NULL"),
            sel(&c, "created_at", "''")
        );
        let rows: Vec<(i64, String, Option<String>, String)> = conn
            .prepare(&sql)
            .and_then(|mut stmt| {
                stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                    .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            })
            .map_err(|err| format!("failed to read imported bookmarks: {err}"))?;
        for (src_id, label, cwd, created_at) in rows {
            let label = memorywhale_cli::sanitize_capture(&label);
            let existing: Option<i64> = conn
                .query_row(
                    "SELECT id FROM bookmarks WHERE label = ?1 AND created_at = ?2",
                    params![label, created_at],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|err| format!("failed to look up bookmark: {err}"))?;
            if let Some(dest_id) = existing {
                note_map.insert(src_id, dest_id);
            } else {
                conn.execute(
                    "INSERT INTO bookmarks (label, cwd, created_at) VALUES (?1, ?2, ?3)",
                    params![label, cwd, created_at],
                )
                .map_err(|err| format!("failed to merge bookmark: {err}"))?;
                note_map.insert(src_id, conn.last_insert_rowid());
            }
        }
    }

    // Feedback and typed links reference memories by namespaced ids that decode
    // to per-table source row ids. Remap each through the maps built above; a
    // row whose target did not import (documents/agent_turns aren't imported by
    // the CLI, or a duplicate that was filtered) is skipped and counted.
    let remap = |old_id: i64| -> Option<i64> {
        use memorywhale_core::sqlite::{decode_id, encode_id, Source};
        let (source, row) = decode_id(old_id);
        let new_row = match source {
            Source::Command => cmd_map.get(&row),
            Source::Session => session_map.get(&row),
            Source::Note => note_map.get(&row),
            // Documents and conversation turns are desktop-only; the CLI import
            // never inserts them, so nothing can point at them here.
            Source::Document | Source::Conversation => None,
        }?;
        Some(encode_id(source, *new_row))
    };

    let (mut feedback_imported, mut feedback_skipped) = (0i64, 0i64);
    if src_has("retrieval_feedback") {
        type FeedbackRow = (
            i64,
            String,
            String,
            Option<i64>,
            Option<String>,
            Option<String>,
        );
        let rows: Vec<FeedbackRow> = {
            let mut stmt = conn
                .prepare(
                    "SELECT memory_id, kind, created_at, source_session_id, actor, undone_at
                     FROM src.retrieval_feedback s",
                )
                .map_err(|err| format!("failed to read source retrieval feedback: {err}"))?;
            stmt.query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(|err| format!("failed to decode source retrieval feedback: {err}"))?
        };
        for (memory_id, kind, created_at, source_session_id, actor, undone_at) in rows {
            let Some(new_memory_id) = remap(memory_id) else {
                feedback_skipped += 1;
                continue;
            };
            // source_session_id is a raw sessions row id; remap it or drop the
            // stale reference rather than pointing at an unrelated local row.
            let new_session_id = source_session_id.and_then(|id| session_map.get(&id).copied());
            // No natural unique key, so dedupe on the identifying tuple to keep
            // re-import idempotent (actor is nullable; IS matches NULL).
            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM retrieval_feedback
                     WHERE memory_id = ?1 AND kind = ?2 AND created_at = ?3 AND actor IS ?4",
                    params![new_memory_id, kind, created_at, actor],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if exists == 0 {
                conn.execute(
                    "INSERT INTO retrieval_feedback
                        (memory_id, kind, created_at, source_session_id, actor, undone_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        new_memory_id,
                        kind,
                        created_at,
                        new_session_id,
                        actor,
                        undone_at
                    ],
                )
                .map_err(|err| format!("failed to merge retrieval feedback: {err}"))?;
            }
            feedback_imported += 1;
        }
    }

    let (mut links_imported, mut links_skipped) = (0i64, 0i64);
    if src_has("memory_links") {
        let rows: Vec<(i64, i64, String, Option<String>)> = {
            let mut stmt = conn
                .prepare("SELECT from_id, to_id, relation, created_at FROM src.memory_links s")
                .map_err(|err| format!("failed to read source memory links: {err}"))?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
                .map_err(|err| format!("failed to decode source memory links: {err}"))?
        };
        for (from_id, to_id, relation, created_at) in rows {
            let (Some(new_from), Some(new_to)) = (remap(from_id), remap(to_id)) else {
                links_skipped += 1;
                continue;
            };
            // PRIMARY KEY (from_id, to_id, relation) makes this idempotent.
            conn.execute(
                "INSERT OR IGNORE INTO memory_links (from_id, to_id, relation, created_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![new_from, new_to, relation, created_at],
            )
            .map_err(|err| format!("failed to merge memory link: {err}"))?;
            links_imported += 1;
        }
    }

    // Knowledge memory: decided statements only, in the state they were decided.
    let knowledge = if src_has("knowledge_memories") && src_has("knowledge_sources") {
        memorywhale_cli::knowledge::merge_from(&conn)?
    } else {
        Default::default()
    };

    conn.execute("DETACH DATABASE src", [])
        .map_err(|err| format!("failed to detach source: {err}"))?;
    if knowledge.arrived() > 0 || knowledge.known > 0 {
        eprintln!(
            "mw: knowledge: {} statement(s) arrived as decided there ({} approved, {} rejected, {} archived); {} already here and left as they are. Private and undecided statements were not copied.",
            knowledge.arrived(),
            knowledge.approved,
            knowledge.rejected,
            knowledge.archived,
            knowledge.known
        );
    }
    if feedback_imported > 0 || feedback_skipped > 0 {
        eprintln!(
            "mw: imported {feedback_imported} retrieval feedback record(s), skipped {feedback_skipped} (target memory absent)"
        );
    }
    if links_imported > 0 || links_skipped > 0 {
        eprintln!(
            "mw: imported {links_imported} memory link(s), skipped {links_skipped} (target memory absent)"
        );
    }

    // Rebuild the searchable argument rows for any newly imported command runs.
    rebuild_missing_arguments(&conn)?;

    // Imported failures arrive without a fingerprint; group them with local
    // recurrences (idempotent: only fills rows that still lack one).
    memorywhale_cli::backfill_error_fingerprints(&conn)?;
    let after_runs: i64 = conn
        .query_row("SELECT COUNT(*) FROM command_runs", [], |r| r.get(0))
        .unwrap_or(before_runs);
    let after_sessions: i64 = conn
        .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
        .unwrap_or(before_sessions);
    println!(
        "mw: imported {} new command run(s) and {} new session(s) from {}",
        after_runs - before_runs,
        after_sessions - before_sessions,
        src.display()
    );
    Ok(())
}

/// Column names present in an attached-source table (`src.<table>`).
fn src_columns(conn: &Connection, table: &str) -> std::collections::HashSet<String> {
    let mut set = std::collections::HashSet::new();
    if let Ok(mut stmt) = conn.prepare("SELECT name FROM pragma_table_info(?1, 'src')") {
        if let Ok(it) = stmt.query_map(params![table], |r| r.get::<_, String>(0)) {
            for c in it.flatten() {
                set.insert(c);
            }
        }
    }
    set
}

/// Split argv into the searchable command_arguments table for any command_run
/// that has none yet (imported rows arrive without their argument rows).
fn rebuild_missing_arguments(conn: &Connection) -> Result<(), String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, argv_json FROM command_runs
             WHERE id NOT IN (SELECT DISTINCT command_run_id FROM command_arguments)",
        )
        .map_err(|err| format!("failed to find runs missing arguments: {err}"))?;
    let rows: Vec<(i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|err| format!("query error: {err}"))?
        .filter_map(Result::ok)
        .collect();
    for (id, argv_json) in rows {
        let argv: Vec<String> = serde_json::from_str(&argv_json).unwrap_or_default();
        for (position, value) in argv.iter().enumerate() {
            conn.execute(
                "INSERT INTO command_arguments (command_run_id, position, value) VALUES (?1, ?2, ?3)",
                params![id, position as i64, value],
            )
            .map_err(|err| format!("failed to insert argument: {err}"))?;
        }
    }
    Ok(())
}

/// Search remembered commands, sessions, and notes — ranked by the explainable
/// engine (`memorywhale-core`) rather than a raw LIKE scan, so the best match rises to
/// the top with a score and, under `--explain`, the per-signal breakdown behind
/// it. The everyday "where did I see that error?" command.
///
/// The CLI runs the engine in its lexical mode (term overlap) — no Ollama, no
/// embedding cache — so it stays dependency-light and works fully offline. The
/// desktop app attaches semantic embeddings over the same engine + loader.
/// Provenance for one remembered note, e.g. "remembered by Claude Code on
/// 2026-07-12 during session #41". Looked up per hit — only note-sourced
/// results have one, and a search returns at most 20.
fn note_provenance(conn: &Connection, id: i64) -> Option<String> {
    conn.query_row(
        "SELECT author_kind, author_name, created_at, source_session_id
         FROM bookmarks WHERE id = ?1",
        params![id],
        |r| {
            Ok(memorywhale_cli::provenance_label(
                &r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?.as_deref(),
                &r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                r.get::<_, Option<i64>>(3)?,
            ))
        },
    )
    .ok()
}

/// `--project` / `--machine` / `--since` as parsed off a command line.
#[derive(Default)]
struct Scope {
    project: Option<String>,
    machine: Option<String>,
    since: Option<String>,
}

impl Scope {
    /// Pull the scope flags out of `args`, returning them plus the leftovers.
    fn take(args: &[String]) -> Result<(Scope, Vec<String>), String> {
        let mut scope = Scope::default();
        let mut rest = Vec::new();
        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            let slot = match arg.as_str() {
                "--project" => &mut scope.project,
                "--machine" => &mut scope.machine,
                "--since" => &mut scope.since,
                _ => {
                    rest.push(arg.clone());
                    continue;
                }
            };
            *slot = Some(
                iter.next()
                    .cloned()
                    .ok_or_else(|| format!("{arg} requires a value"))?,
            );
        }
        if let Some(spec) = &scope.since {
            memorywhale_cli::parse_since(spec)?; // fail fast on a bad window
        }
        // `--project project:demo` and `--project demo` mean the same thing.
        scope.project = scope
            .project
            .map(|p| p.trim_start_matches("project:").to_string())
            .filter(|p| !p.is_empty());
        Ok((scope, rest))
    }

    /// Cutoff timestamp for `--since`, relative to `now`.
    fn cutoff(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        let spec = self.since.as_ref()?;
        Some(now - memorywhale_cli::parse_since(spec).ok()?)
    }

    /// The scope as engine task tags, so task-relevance scoring can fire on
    /// memories that mention the project or machine.
    fn task_tags(&self) -> Vec<String> {
        [self.project.as_ref(), self.machine.as_ref()]
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    }
}

/// Render hits from an external engine (MemPalace) — no local ids, so no
/// `mw replay/show` action or provenance lookup; the reason string already
/// carries the source ("mempalace semantic score 0.87").
fn print_external_hits(query: &str, hits: &[memorywhale_core::ScoredMemory], explain: bool) {
    println!("# matches for {query:?}  (mempalace)\n");
    if hits.is_empty() {
        println!("(none)");
        return;
    }
    for sm in hits {
        let snippet: String = sm
            .memory
            .text
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .chars()
            .take(100)
            .collect();
        println!(
            "{:>3}%  [mempalace · {}] {}",
            sm.percent(),
            memorywhale_core::provenance::label(sm.memory.agent.as_deref()),
            snippet
        );
        if explain {
            for reason in sm.reasons() {
                println!("      {reason}");
            }
        }
    }
}

/// Push local memories into a running MemPalace server so it can search your
/// terminal history semantically. Maps each memory to a MemPalace drawer:
/// `--wing` (default "memorywhale") groups them, and the source kind (command /
/// session / note / …) becomes the room. `mempalace_checkpoint` on the server
/// side semantic-dedups, so re-running is safe and only files what's new.
fn sync_mempalace(args: &[String]) -> Result<(), String> {
    let mut wing = "memorywhale".to_string();
    let mut limit: usize = 0; // 0 = all
    let mut dry_run = false;
    let mut iter = args.iter();
    while let Some(a) = iter.next() {
        match a.as_str() {
            "--wing" => wing = iter.next().ok_or("--wing needs a value")?.clone(),
            "--limit" => {
                limit = iter
                    .next()
                    .and_then(|v| v.parse().ok())
                    .ok_or("--limit needs a number")?
            }
            "--dry-run" => dry_run = true,
            other => return Err(format!("unexpected argument {other:?}; run mw --help")),
        }
    }

    let argv = memorywhale_cli::mempalace_argv()
        .ok_or("no mempalace_command configured in config.toml")?;
    let (cmd, rest) = argv.split_first().expect("mempalace_argv is non-empty");

    let mut conn = open_session_db()?;
    memorywhale_cli::migrate(&conn)?; // brings up the mempalace_sync table (v5)
    let mut mems = memorywhale_core::sqlite::load_memories(&conn)
        .map_err(|e| format!("failed to load memories for sync: {e}"))?;
    if limit > 0 && mems.len() > limit {
        mems.truncate(limit);
    }
    // Render each memory into its target drawer, carrying provenance into the
    // content and computing the change-key hash over the final string.
    let desired: Vec<memorywhale_cli::DesiredDrawer> = mems
        .iter()
        .filter(|m| !m.text.trim().is_empty())
        .map(|m| {
            let (source, real_id) = memorywhale_core::sqlite::decode_id(m.id);
            let (content, added_by) = drawer_content(&conn, m, source, real_id);
            memorywhale_cli::DesiredDrawer {
                mw_id: m.id,
                wing: wing.clone(),
                room: source.tag().to_string(),
                content_hash: memorywhale_cli::content_hash(&content),
                content,
                added_by,
            }
        })
        .collect();

    if desired.is_empty() {
        println!("Nothing to sync (no memories found).");
        return Ok(());
    }

    let existing = memorywhale_cli::load_sync_map(&conn)?;
    let plan = memorywhale_cli::plan_sync(&existing, &desired);

    if dry_run {
        println!(
            "Plan for wing {wing:?}: {} to add, {} to update (delete+add), {} unchanged.",
            plan.added(),
            plan.updated(),
            plan.unchanged
        );
        return Ok(());
    }

    if plan.items.is_empty() {
        println!(
            "Already up to date (wing {wing:?}): 0 added, 0 updated, {} unchanged.",
            plan.unchanged
        );
        return Ok(());
    }

    // Build the op stream: each update deletes its old drawer, then every item
    // adds a fresh one. Adds come back in item order (deletes carry no result).
    let mut ops: Vec<memorywhale_core::engine::SyncOp> = Vec::new();
    for it in &plan.items {
        if let Some(old) = &it.old_drawer_id {
            ops.push(memorywhale_core::engine::SyncOp::Delete {
                drawer_id: old.clone(),
            });
        }
        ops.push(memorywhale_core::engine::SyncOp::Add {
            wing: it.wing.clone(),
            room: it.room.clone(),
            content: it.content.clone(),
            added_by: it.added_by.clone(),
        });
    }

    let add_tool = memorywhale_cli::mempalace_add_tool();
    let delete_tool = memorywhale_cli::mempalace_delete_tool();
    let results = memorywhale_core::engine::sync_ops(cmd, rest, &add_tool, &delete_tool, &ops)
        .map_err(|e| format!("mempalace sync failed: {e:#}"))?;

    // New drawer_ids, in the same order as plan.items (one Add each).
    let new_ids: Vec<String> = results
        .into_iter()
        .filter_map(|r| match r {
            memorywhale_core::engine::SyncResult::Added { drawer_id } => Some(drawer_id),
            memorywhale_core::engine::SyncResult::Deleted => None,
        })
        .collect();
    if new_ids.len() != plan.items.len() {
        return Err(format!(
            "mempalace returned {} drawer id(s) for {} add(s)",
            new_ids.len(),
            plan.items.len()
        ));
    }

    let synced_at = Utc::now().to_rfc3339();
    let rows: Vec<(i64, String, String, String)> = plan
        .items
        .iter()
        .zip(&new_ids)
        .map(|(it, id)| {
            (
                it.mw_id,
                it.wing.clone(),
                id.clone(),
                it.content_hash.clone(),
            )
        })
        .collect();
    memorywhale_cli::record_sync(&mut conn, &rows, &synced_at)?;

    println!(
        "Synced to MemPalace (wing {wing:?}): {} added, {} updated, {} unchanged, {} deleted.",
        plan.added(),
        plan.updated(),
        plan.unchanged,
        plan.updated()
    );
    Ok(())
}

/// Render one memory into its MemPalace drawer content + `added_by`. Prefixes a
/// stable `[memorywhale <source> #<realid>]` provenance tag; for notes it also
/// appends the human-readable provenance line and attributes `added_by` to the
/// note's author.
fn drawer_content(
    conn: &Connection,
    m: &memorywhale_core::Memory,
    source: memorywhale_core::sqlite::Source,
    real_id: i64,
) -> (String, String) {
    let tag = format!("[memorywhale {} #{}]", source.tag(), real_id);
    let mut content = format!("{tag}\n{}", m.text);
    let mut added_by = "memorywhale".to_string();
    if source == memorywhale_core::sqlite::Source::Note {
        if let Some((label, author)) = note_meta(conn, real_id) {
            content.push_str(&format!("\n({label})"));
            added_by = author;
        }
    }
    (content, added_by)
}

/// A note's provenance label plus its `added_by` attribution (author name, else
/// author kind). `None` if the row is gone or predates the provenance columns.
fn note_meta(conn: &Connection, id: i64) -> Option<(String, String)> {
    conn.query_row(
        "SELECT author_kind, author_name, created_at, source_session_id
         FROM bookmarks WHERE id = ?1",
        params![id],
        |r| {
            let kind: String = r.get(0)?;
            let name: Option<String> = r.get(1)?;
            let created: String = r.get::<_, Option<String>>(2)?.unwrap_or_default();
            let sid: Option<i64> = r.get(3)?;
            let label = memorywhale_cli::provenance_label(&kind, name.as_deref(), &created, sid);
            let added_by = name.filter(|n| !n.is_empty()).unwrap_or(kind);
            Ok((label, added_by))
        },
    )
    .ok()
}

/// Pull `--ranking <mode>` (or inline `ranking:<mode>`) out of the search args.
/// Only the option's own value is consumed, so a plain `bayesian` query word
/// stays a search term. A missing or unknown mode is a usage error.
fn take_ranking(
    args: &[String],
) -> Result<(Option<memorywhale_core::Ranking>, Vec<String>), String> {
    let mut ranking = None;
    let mut rest = Vec::with_capacity(args.len());
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let value = if arg == "--ranking" {
            it.next().ok_or("usage: --ranking default|bayesian")?
        } else if let Some(v) = arg.strip_prefix("ranking:") {
            v
        } else {
            rest.push(arg.clone());
            continue;
        };
        ranking = Some(memorywhale_core::Ranking::parse(value)?);
    }
    Ok((ranking, rest))
}

const CONTRADICTIONS_USAGE: &str = "usage: mw contradictions <memory-id> <memory-id> | list | confirm <flag-id> | reject <flag-id>";

fn contradictions_cmd(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("list") if args.len() == 1 => return list_contradiction_flags(),
        Some(action @ ("confirm" | "reject")) if args.len() == 2 => {
            return review_contradiction_flag(action, &args[1])
        }
        _ if args.len() != 2 => return Err(CONTRADICTIONS_USAGE.into()),
        _ => {}
    }
    let left_id: i64 = args[0].parse().map_err(|_| "invalid left memory id")?;
    let right_id: i64 = args[1].parse().map_err(|_| "invalid right memory id")?;
    let conn = open_session_db()?;
    let memories = memorywhale_core::sqlite::load_memories(&conn).map_err(|e| e.to_string())?;
    let left = memories
        .iter()
        .find(|m| m.id == left_id)
        .ok_or("left memory not found")?;
    let right = memories
        .iter()
        .find(|m| m.id == right_id)
        .ok_or("right memory not found")?;
    println!("heuristic review: no semantic truth claim; original records are preserved");
    println!(
        "LEFT #{left_id}: {}\nRIGHT #{right_id}: {}",
        compare_text(&left.text),
        compare_text(&right.text)
    );
    let flag = memorywhale_core::contradiction::inspect(left, right)
        .ok_or("no lexical contradiction signal found")?;
    // One flag per unordered pair: store it low id first, and reuse an
    // existing flag (with its review status) instead of adding a duplicate.
    let (lo, hi) = (
        flag.left_id.min(flag.right_id),
        flag.left_id.max(flag.right_id),
    );
    conn.execute(
        "INSERT INTO contradiction_flags (left_memory_id,right_memory_id,score,reason,created_at)
         VALUES (?1,?2,?3,?4,?5) ON CONFLICT(left_memory_id,right_memory_id) DO NOTHING",
        rusqlite::params![lo, hi, flag.score, flag.reason, Utc::now().to_rfc3339()],
    )
    .map_err(|e| e.to_string())?;
    let (id, status): (i64, String) = conn
        .query_row(
            "SELECT id, status FROM contradiction_flags WHERE left_memory_id=?1 AND right_memory_id=?2",
            rusqlite::params![lo, hi],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| e.to_string())?;
    println!(
        "FLAG #{id} {status}: {} (score {:.2})",
        compare_text(&flag.reason),
        flag.score
    );
    Ok(())
}

fn list_contradiction_flags() -> Result<(), String> {
    let conn = open_session_db()?;
    let mut stmt = conn
        .prepare("SELECT id, left_memory_id, right_memory_id, score, status, created_at, reviewed_at FROM contradiction_flags ORDER BY status != 'pending', id")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(format!(
                "flag #{} {} memories #{} vs #{} score {:.2} created {}{}",
                r.get::<_, i64>(0)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?
                    .map(|t| format!(" reviewed {t}"))
                    .unwrap_or_default()
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut any = false;
    for row in rows {
        println!("{}", row.map_err(|e| e.to_string())?);
        any = true;
    }
    if !any {
        println!("no contradiction flags");
    }
    Ok(())
}

/// `confirm` / `reject` a flag. Only the flag row changes; memories are untouched.
fn review_contradiction_flag(action: &str, id: &str) -> Result<(), String> {
    let id: i64 = id.parse().map_err(|_| "invalid flag id")?;
    let status = if action == "confirm" {
        "confirmed"
    } else {
        "rejected"
    };
    let conn = open_session_db()?;
    let changed = conn
        .execute(
            "UPDATE contradiction_flags SET status = ?1, reviewed_at = ?2 WHERE id = ?3",
            rusqlite::params![status, Utc::now().to_rfc3339(), id],
        )
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err(format!("contradiction flag #{id} not found"));
    }
    println!("flag #{id} {status}");
    Ok(())
}

fn search_memory(args: &[String]) -> Result<(), String> {
    if let Some(at) = args.iter().position(|a| a == "--on") {
        let host = args.get(at + 1).ok_or("--on needs an SSH host")?;
        let rest: Vec<String> = [&args[..at], &args[at + 2..]].concat();
        return search_on_host(host, &rest);
    }
    let (scope, args) = Scope::take(args)?;
    let (ranking, args) = take_ranking(&args)?;
    let explain = args.iter().any(|a| a == "--explain");
    // Opt-in: recorded feedback reweights the retrieved order. Off by default,
    // so the default ranking and output are byte-for-byte unchanged.
    let use_feedback = args.iter().any(|a| a == "--use-feedback");
    let mut mode_value: Option<String> = None;
    let mut terms: Vec<&str> = Vec::new();
    let mut iter = args.iter();
    while let Some(a) = iter.next() {
        let value = if a == "--mode" {
            Some(
                iter.next()
                    .ok_or("--mode needs a value: evidence|lessons|recipes|failures")?
                    .clone(),
            )
        } else {
            a.strip_prefix("--mode=").map(str::to_owned)
        };
        match value {
            Some(v) if mode_value.is_some() => {
                return Err(format!("--mode given more than once (second value: {v:?})"))
            }
            Some(v) => mode_value = Some(v),
            None if a == "--explain" || a == "--use-feedback" => {}
            None => terms.push(a.as_str()),
        }
    }
    let mode = mode_value
        .as_deref()
        .map(memorywhale_cli::SearchMode::parse)
        .transpose()?;
    // Pull inline `tag:`/`source:`/`agent:`/`before:`/`after:`/`limit:` filters out of the
    // terms; whatever's left is the free-text query.
    let (filters, query) = memorywhale_cli::parse_search_filters(&terms)?;
    let has_filter = !filters.tags.is_empty()
        || !filters.sources.is_empty()
        || !filters.agents.is_empty()
        || filters.before.is_some()
        || filters.after.is_some();
    if query.is_empty() && !has_filter {
        return Err(
            "usage: mw search <text> [--mode evidence|lessons|recipes|failures] [--ranking default|bayesian] [--use-feedback] [--explain] [tag:X] [source:command|session|note|document|conversation] [agent:claude|rho|cursor|codewhale|codex|gemini|pi|kiro|terminal] [after:YYYY-MM-DD] [before:YYYY-MM-DD] [limit:N] [--project X] [--machine Y] [--since 7d] [--on SSH-HOST]"
                .to_string(),
        );
    }

    // External semantic engine (MemPalace), if the user opted in via config. It
    // ranks server-side over its own corpus, so the local scope filters don't
    // apply. If the server is unreachable we print a notice and fall through to
    // the builtin engine over local memory, so a misconfig never hard-fails.
    // An explicit mode or `--ranking` is enforced by the builtin engine, so
    // either one skips MemPalace. `--use-feedback` reweights by local feedback
    // keyed to local memory ids, which don't apply to MemPalace's own corpus, so
    // it skips MemPalace too.
    if !has_filter && mode.is_none() && ranking.is_none() && !use_feedback {
        if let Some(argv) = memorywhale_cli::mempalace_command() {
            let (cmd, rest) = argv.split_first().expect("mempalace_command is non-empty");
            let eng = memorywhale_core::engine::MemPalaceEngine::new(cmd.clone(), rest.to_vec())
                .with_tool(memorywhale_cli::mempalace_search_tool());
            match eng.try_retrieve(&memorywhale_core::Query::new(&query, Utc::now()), 20) {
                Ok(hits) => {
                    print_external_hits(&query, &hits, explain);
                    return Ok(());
                }
                Err(e) => {
                    eprintln!("mw: mempalace unavailable ({e:#}); using the local engine");
                }
            }
        }
    }

    // Opening the db migrates it, so the provenance and scope columns exist
    // before the loader reads them; the loader also skips unapproved notes.
    let conn = open_session_db()?;

    // One loader, one engine — the same code path the desktop Recall panel uses.
    // "now" is supplied here by the caller so scoring stays deterministic.
    let now = Utc::now();
    let mems = memorywhale_core::sqlite::load_memories(&conn)
        .map_err(|e| format!("failed to load memories for search: {e}"))?;
    // No flags => `mems` comes back untouched, i.e. exactly the old behaviour.
    let mems = memorywhale_cli::scope_memories(
        &conn,
        mems,
        scope.project.as_deref(),
        None,
        scope.machine.as_deref(),
        scope.cutoff(now),
    )
    .map_err(|e| format!("failed to apply memory scope: {e}"))?;
    let mems = if let Some(mode) = mode {
        mode.apply(mems)
    } else {
        mems
    };
    // Inline tag:/source:/before:/after: filters narrow the set before ranking.
    let mems = memorywhale_cli::filter_memories(mems, &filters);
    let engine = memorywhale_core::engine::BuiltinEngine::new(mems).with_store_context(&conn);
    let mut q = memorywhale_core::Query::new(&query, now);
    if let Some(ranking) = ranking {
        q = q.with_ranking(ranking);
    }
    let tags = scope.task_tags();
    if !tags.is_empty() {
        q = q.with_task(tags);
    }
    // limit:N caps the ranked results; default matches the previous behaviour.
    let mut hits = engine.retrieve_matches(&q, filters.limit.unwrap_or(20));
    // Opt-in: recorded feedback reorders the retrieved set (order only; scores
    // and their explanations are untouched). Empty when the flag is off.
    let feedback_net = if use_feedback {
        memorywhale_cli::feedback_rerank(&conn, &mut hits)
    } else {
        std::collections::HashMap::new()
    };

    if hits.is_empty() {
        println!("Insufficient evidence: no content matches for {query:?}. Try a more specific error or command.");
        return Ok(());
    }

    let fb_note = if use_feedback {
        "; feedback-adjusted"
    } else {
        ""
    };
    if q.ranking == memorywhale_core::Ranking::Bayesian {
        println!(
            "# matches for {query:?}  (ranked by posterior_proxy; not a calibrated probability{fb_note})\n"
        );
    } else {
        println!("# matches for {query:?}  (ranked{fb_note})\n");
    }
    if hits.is_empty() {
        println!("(none)");
        return Ok(());
    }
    for sm in &hits {
        let (source, real_id) = memorywhale_core::sqlite::decode_id(sm.memory.id);
        let action = match source {
            memorywhale_core::sqlite::Source::Command => format!("  — `mw replay {real_id}`"),
            memorywhale_core::sqlite::Source::Session => format!("  — `mw show {real_id}`"),
            _ => String::new(),
        };
        let snippet = sm
            .memory
            .text
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        let snippet: String = snippet.chars().take(100).collect();
        // Only remembered notes carry provenance — who wrote this lesson, and when.
        let agent = memorywhale_core::provenance::label(sm.memory.agent.as_deref());
        let prov = match source {
            memorywhale_core::sqlite::Source::Note => note_provenance(&conn, real_id)
                .map(|p| format!("  ({p})"))
                .unwrap_or_default(),
            _ => String::new(),
        };
        println!(
            "{:>3}%  [{} · {}] #{} {}{}{}",
            sm.percent(),
            source.tag(),
            agent,
            sm.memory.id,
            snippet,
            action,
            prov
        );
        if explain {
            // Full per-signal breakdown + reasons (reuses the engine's view).
            for line in sm.explain().lines() {
                println!("      {line}");
            }
            if use_feedback {
                let net = feedback_net.get(&sm.memory.id).copied().unwrap_or(0);
                println!("      feedback: {}", memorywhale_cli::feedback_explain(net));
            }
            println!();
        }
    }
    Ok(())
}

/// One recognizable git failure shape: how to spot it (substrings to look for
/// in the captured stderr/stdout, matched case-insensitively), what it means,
/// the fix, and the terms to use when checking whether this has happened
/// before.
struct GitPattern {
    label: &'static str,
    matches: &'static [&'static str],
    explain: &'static str,
    fix: &'static [&'static str],
    search_terms: &'static [&'static str],
}

const GIT_PATTERNS: &[GitPattern] = &[
    GitPattern {
        label: "push rejected — the remote has commits you don't have",
        matches: &["[rejected]", "non-fast-forward", "failed to push some refs"],
        explain: "Someone (or another one of your machines) pushed to this branch since you last fetched. Git refuses to push over commits you haven't seen, so nothing was lost.",
        fix: &[
            "git fetch origin",
            "git pull --rebase        # replay your commits on top of theirs (or: git pull, for a merge commit)",
            "# resolve any conflicts the rebase reports, then:",
            "git push",
        ],
        search_terms: &["non-fast-forward", "rejected"],
    },
    GitPattern {
        label: "merge conflict",
        matches: &["conflict (", "automatic merge failed", "fix conflicts and then commit"],
        explain: "Two changes touched the same lines and git couldn't reconcile them automatically. Nothing is broken — the conflicted files just need a decision.",
        fix: &[
            "git status                    # lists the conflicted files",
            "# open each one; resolve the <<<<<<< / ======= / >>>>>>> markers",
            "git add <file>                 # mark each one resolved",
            "git rebase --continue          # (or `git commit`, if this was a merge not a rebase)",
            "# stuck? `git rebase --abort` / `git merge --abort` undoes everything, no risk",
        ],
        search_terms: &["conflict", "automatic merge failed"],
    },
    GitPattern {
        label: "local changes would be overwritten (dirty working tree)",
        matches: &[
            "please commit your changes or stash them",
            "would be overwritten by",
            "your local changes to the following files would be overwritten",
        ],
        explain: "The operation (checkout/rebase/pull/merge) needs a clean working tree, but you have uncommitted edits in the way.",
        fix: &[
            "git stash                     # shelve your uncommitted changes",
            "# retry the original command",
            "git stash pop                 # bring your changes back",
        ],
        search_terms: &["commit your changes or stash them"],
    },
    GitPattern {
        label: "diverged branches — no reconcile strategy configured",
        matches: &["divergent branches", "need to specify how to reconcile"],
        explain: "Your branch and its remote have both moved since the last common commit, and git wants to know whether to merge or rebase before it'll pull.",
        fix: &[
            "git config --global pull.rebase true   # make `git pull` always rebase (recommended)",
            "git pull",
        ],
        search_terms: &["divergent branches", "reconcile"],
    },
    GitPattern {
        label: "refusing to merge unrelated histories",
        matches: &["refusing to merge unrelated histories"],
        explain: "The two branches don't share a common ancestor commit — usually from re-initializing a repo or pulling into a freshly `git init`'d directory.",
        fix: &["git pull origin <branch> --allow-unrelated-histories   # only if this merge is actually intentional"],
        search_terms: &["unrelated histories"],
    },
    GitPattern {
        label: "SSH authentication failure",
        matches: &["permission denied (publickey)", "could not read from remote repository"],
        explain: "The remote rejected your SSH key — it's missing, not loaded in the agent, or not added to your GitHub/GitLab account.",
        fix: &[
            "ssh -T git@github.com          # confirms whether auth actually works",
            "ssh-add -l                     # is your key loaded in the agent?",
            "ssh-add ~/.ssh/id_ed25519       # (or your key's path) load it",
        ],
        search_terms: &["permission denied (publickey)"],
    },
];

fn classify_git_failure(text: &str) -> Option<&'static GitPattern> {
    let hay = text.to_lowercase();
    GIT_PATTERNS
        .iter()
        .find(|p| p.matches.iter().any(|m| hay.contains(m)))
}

/// Diagnose the last failed `git` command (or a specific `command_run` id):
/// what the error means, the fix, and whether this exact class of failure has
/// come up before — in past command runs or a remembered lesson.
type GitFailureRow = (
    i64,
    String,
    Option<i64>,
    String,
    String,
    String,
    Option<String>,
);

fn git_fix_cmd(args: &[String]) -> Result<(), String> {
    let conn = open_session_db()?;

    let row: Option<GitFailureRow> = if let Some(id_str) = args.first() {
        let id: i64 = id_str
            .parse()
            .map_err(|_| format!("invalid id {id_str:?}"))?;
        match conn.query_row(
            "SELECT id, argv_json, exit_code, stdout, stderr, created_at, agent FROM command_runs WHERE id = ?1",
            params![id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        ) {
            Ok(r) => Some(r),
            Err(rusqlite::Error::QueryReturnedNoRows) => return Err(format!("no command run #{id}")),
            Err(e) => return Err(format!("failed to read command run: {e}")),
        }
    } else {
        conn.query_row(
            "SELECT id, argv_json, exit_code, stdout, stderr, created_at, agent FROM command_runs
             WHERE command LIKE 'git%' AND exit_code IS NOT NULL AND exit_code != 0
             ORDER BY id DESC LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .ok()
    };

    let Some((id, argv_json, exit_code, stdout, stderr, created_at, agent)) = row else {
        println!(
            "mw: no recent failed git commands found.\n\
             Give a specific id with `mw git-fix <id>`, or make sure MemoryWhale is\n\
             capturing your shell — `mw doctor` checks the install, `mw global on`\n\
             turns on auto-recording."
        );
        return Ok(());
    };

    let argv: Vec<String> = serde_json::from_str(&argv_json).unwrap_or_default();
    println!(
        "# git-fix: command_run #{id} — `{}` (exit {}, {created_at}, agent: {})\n",
        argv.join(" "),
        exit_code.unwrap_or(-1),
        memorywhale_core::provenance::label(agent.as_deref())
    );

    let haystack = format!("{stderr}\n{stdout}");
    match classify_git_failure(&haystack) {
        Some(pattern) => {
            println!("## {}\n", pattern.label);
            println!("{}\n", pattern.explain);
            println!("Fix:");
            for step in pattern.fix {
                println!("  {step}");
            }

            // Has this exact class of failure shown up before (or been solved)?
            let like_params: Vec<String> = pattern
                .search_terms
                .iter()
                .map(|term| format!("%{term}%"))
                .collect();
            let cmd_clauses: Vec<String> = (1..=like_params.len())
                .map(|i| format!("(stderr LIKE ?{i} OR stdout LIKE ?{i})"))
                .collect();
            let cmd_sql = format!(
                "SELECT id, created_at FROM command_runs
                 WHERE command LIKE 'git%' AND id != {id} AND ({})
                 ORDER BY id DESC LIMIT 3",
                cmd_clauses.join(" OR ")
            );
            let mut past_ids = Vec::new();
            if let Ok(mut stmt) = conn.prepare(&cmd_sql) {
                if let Ok(rows) = stmt
                    .query_map(rusqlite::params_from_iter(like_params.iter()), |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                    })
                {
                    past_ids.extend(rows.flatten());
                }
            }

            let bm_clauses: Vec<String> = (1..=like_params.len())
                .map(|i| format!("label LIKE ?{i}"))
                .collect();
            let bm_sql = format!(
                "SELECT label, created_at FROM bookmarks
                 WHERE approved = 1 AND status = 'active' AND ({}) ORDER BY id DESC LIMIT 3",
                bm_clauses.join(" OR ")
            );
            let mut lessons = Vec::new();
            if let Ok(mut stmt) = conn.prepare(&bm_sql) {
                if let Ok(rows) = stmt
                    .query_map(rusqlite::params_from_iter(like_params.iter()), |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                    })
                {
                    lessons.extend(rows.flatten());
                }
            }

            println!();
            if !lessons.is_empty() {
                println!("You've saved a lesson about this before:");
                for (label, at) in &lessons {
                    println!("  - ({at}): {label}");
                }
            } else if !past_ids.is_empty() {
                println!(
                    "You've hit this before ({} time(s)) but never saved the fix:",
                    past_ids.len()
                );
                for (pid, at) in &past_ids {
                    println!("  - command_run #{pid} ({at}) — `mw git-fix {pid}` to see it, `mw show {pid}` for detail");
                }
            } else {
                println!("First time this has shown up in your recorded memory.");
            }
            println!("\nOnce it's resolved, save the fix so this is instant next time:");
            println!("  mw remember \"<what actually fixed it>\"");
        }
        None => {
            println!(
                "Didn't recognize this failure pattern. Raw error:\n\n  {}\n",
                stderr
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or(stderr.trim())
                    .trim()
            );
            println!("`git status` is usually the fastest way to see what git wants next.");
            println!("Once you've fixed it, save it: `mw remember \"<what fixed it>\"` — the next unrecognized case gets easier to add to `mw git-fix` too.");
        }
    }
    Ok(())
}

/// Export a recorded session as agent-ready Markdown on stdout — pipe it to a
/// file or the clipboard and paste it into an AI agent later. With an id it
/// exports that session; otherwise the most recent one. Also appends a few
/// recent failures for context.
fn agent_cmd(args: &[String]) -> Result<(), String> {
    let conn = open_session_db()?;

    let session = if let Some(id_str) = args.first() {
        let id: i64 = id_str
            .parse()
            .map_err(|_| format!("invalid session id {id_str:?}"))?;
        match conn.query_row(
            "SELECT id, notes, started_at, transcript FROM sessions WHERE id = ?1",
            params![id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        ) {
            Ok(row) => Some(row),
            Err(rusqlite::Error::QueryReturnedNoRows) => return Err(format!("no session #{id}")),
            Err(e) => return Err(format!("failed to read session: {e}")),
        }
    } else {
        conn.query_row(
            "SELECT id, notes, started_at, transcript FROM sessions
             ORDER BY started_at DESC LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        )
        .ok()
    };

    // Everything below goes to stdout so `mw agent | pbcopy` / `> file.md` is clean.
    println!("# Terminal history from MemoryWhale\n");
    println!(
        "Below is recorded terminal activity — commands, output, and errors. \
         Please help me understand or debug what happened.\n"
    );

    if let Some((id, notes, started_at, transcript)) = session {
        println!("## Session #{id} — {started_at}");
        if !notes.trim().is_empty() {
            println!("notes: {}", notes.trim());
        }
        println!("\n```text\n{}\n```\n", transcript.trim());
    } else {
        println!("_(no recorded sessions yet)_\n");
    }

    // A few recent failures for extra context.
    let mut stmt = conn
        .prepare(
            "SELECT argv_json, exit_code, stderr, created_at, agent FROM command_runs
             WHERE exit_code IS NOT NULL AND exit_code != 0
             ORDER BY id DESC LIMIT 5",
        )
        .map_err(|err| format!("failed to prepare command query: {err}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })
        .map_err(|err| format!("failed to read command runs: {err}"))?;
    let mut any = false;
    for row in rows {
        let (argv_json, code, stderr, at, agent) =
            row.map_err(|err| format!("row error: {err}"))?;
        if !any {
            println!("## Recent failed commands\n");
            any = true;
        }
        let argv: Vec<String> = serde_json::from_str(&argv_json).unwrap_or_default();
        println!(
            "- `{}` (exit {}, {}, agent: {})",
            argv.join(" "),
            code.unwrap_or(-1),
            at,
            memorywhale_core::provenance::label(agent.as_deref())
        );
        let tail = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        if !tail.is_empty() {
            println!("  ```\n  {tail}\n  ```");
        }
    }

    eprintln!("\nmw: tip — `mw agent > session.md` to save, or `mw agent | pbcopy` to copy.");
    Ok(())
}

/// Preserve the literal prompt on pipes, but escape terminal control sequences on screen.
fn print_preview(text: &str) -> Result<(), String> {
    use std::io::IsTerminal;
    let mut out = std::io::stdout().lock();
    if out.is_terminal() {
        let mut safe = String::new();
        for c in text.chars() {
            if c.is_control() && !matches!(c, '\n' | '\t') {
                safe.extend(c.escape_default());
            } else {
                safe.push(c);
            }
        }
        writeln!(out, "{safe}")
    } else {
        out.write_all(text.as_bytes())
    }
    .map_err(|e| e.to_string())
}

/// Copy text to the system clipboard via whichever tool exists. Returns false
/// if none is available (caller prints the payload instead).
fn copy_to_clipboard(text: &str) -> bool {
    use std::io::Write as _;
    // Windows: clip.exe decodes stdin differently across Windows versions (the
    // console code page on some, UTF-8 plus a stray byte-order mark on others),
    // so PowerShell's Set-Clipboard, reading stdin as UTF-8, goes first and
    // clip.exe is only the fallback.
    const SET_CLIPBOARD: &str = "[Console]::InputEncoding = [Text.Encoding]::UTF8; \
                                 Set-Clipboard -Value ([Console]::In.ReadToEnd())";
    let windows: &[(&str, &[&str])] = &[
        (
            "powershell",
            &["-NoProfile", "-NonInteractive", "-Command", SET_CLIPBOARD],
        ),
        ("clip", &[]),
    ];
    let unix: &[(&str, &[&str])] = &[
        ("pbcopy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("wl-copy", &[]),
    ];
    let payload = text.as_bytes();
    for &(cmd, args) in if cfg!(windows) { windows } else { unix } {
        let child = Command::new(cmd)
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        if let Ok(mut child) = child {
            if let Some(stdin) = child.stdin.as_mut() {
                if stdin.write_all(payload).is_ok() {
                    drop(child.stdin.take());
                    if matches!(child.wait(), Ok(s) if s.success()) {
                        return true;
                    }
                    continue;
                }
            }
            let _ = child.wait();
        }
    }
    false
}

/// Map a chat target name to its URL. Accepts a full http(s) URL verbatim, so
/// any chat provider works: `mw ask --chat https://example.com/chat`.
fn resolve_chat_url(spec: &str) -> String {
    match spec.to_lowercase().as_str() {
        "chatgpt" | "gpt" | "openai" => "https://chatgpt.com".to_string(),
        "claude" => "https://claude.ai/new".to_string(),
        "gemini" => "https://gemini.google.com/app".to_string(),
        s if s.starts_with("http://") || s.starts_with("https://") => spec.to_string(),
        other => {
            eprintln!("mw: unknown chat {other:?} (know: chatgpt, claude, gemini, or a URL) — using chatgpt");
            "https://chatgpt.com".to_string()
        }
    }
}

fn open_url(url: &str) {
    // explorer.exe hands a URL to the default browser without a shell, so a
    // URL with `&` can't be cut short the way `cmd /c start` would. It exits
    // 1 even on success, so only a failure to launch counts.
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let result = Command::new(opener)
        .arg(url)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    let opened = match result {
        Ok(status) => cfg!(windows) || status.success(),
        Err(_) => false,
    };
    if !opened {
        eprintln!("mw: could not open a browser ({opener}); open this link yourself: {url}");
    }
}

/// Package the most recent failure — exact error, similar past failures, saved
/// lessons — into one debugging prompt on the clipboard, and open a chat. The
/// "bring your own AI" bridge: works with the user's ChatGPT/Claude/Gemini
/// subscription, no API key; the human paste is the wire.
fn ask_cmd(args: &[String]) -> Result<(), String> {
    let mut include_session = false;
    let mut no_open = false;
    let mut preview = false;
    // Which chat to open: --chat flag beats the MEMORYWHALE_CHAT env default.
    let mut chat = std::env::var("MEMORYWHALE_CHAT").unwrap_or_else(|_| "chatgpt".to_string());
    let mut question_words: Vec<String> = Vec::new();
    let mut iter = args.iter();
    while let Some(a) = iter.next() {
        match a.as_str() {
            "--session" => include_session = true,
            "--no-open" => no_open = true,
            "--preview" => preview = true,
            "--chat" => {
                chat = iter
                    .next()
                    .cloned()
                    .ok_or_else(|| "--chat needs a value (chatgpt, claude, gemini, or a URL)".to_string())?;
            }
            other if other.starts_with("--") => {
                return Err(format!(
                    "unknown option {other:?}; usage: mw ask [question] [--chat chatgpt|claude|gemini|URL] [--session] [--no-open] [--preview]"
                ))
            }
            other => question_words.push(other.to_string()),
        }
    }
    let chat_url = resolve_chat_url(&chat);
    let question = question_words.join(" ");
    let conn = open_session_db()?;

    // Last non-empty line of a text, char-capped.
    let tail = |text: &str, max: usize| -> String {
        let t = text
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        let chars: Vec<char> = t.chars().collect();
        if chars.len() > max {
            format!("…{}", chars[chars.len() - max..].iter().collect::<String>())
        } else {
            t.to_string()
        }
    };
    // Cap a whole blob to its last `max` chars (keep the end — errors live there).
    let cap_blob = |text: &str, max: usize| -> String {
        let chars: Vec<char> = text.trim().chars().collect();
        if chars.len() > max {
            format!("…{}", chars[chars.len() - max..].iter().collect::<String>())
        } else {
            text.trim().to_string()
        }
    };

    // The most recent failed command.
    let failure = conn
        .query_row(
            "SELECT id, argv_json, cwd, exit_code, stderr, stdout, notes, created_at, agent
             FROM command_runs
             WHERE exit_code IS NOT NULL AND exit_code != 0
             ORDER BY id DESC LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, Option<String>>(8)?,
                ))
            },
        )
        .ok();

    if failure.is_none() && question.is_empty() {
        return Err("no failed commands in memory and no question given.\n\
             Usage: mw ask [question]. Record failures with auto-record (`mw global on`)\n\
             or `mw-run -- <command>`, then `mw ask` packages the latest one."
            .to_string());
    }

    // Words to find related history/lessons: from the error tail + the question.
    let mut terms: Vec<String> = Vec::new();
    if let Some((_, _, _, _, stderr, _, _, _, _)) = &failure {
        terms.extend(
            tail(stderr, 200)
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.len() >= 4)
                .take(6)
                .map(|w| w.to_lowercase()),
        );
    }
    terms.extend(
        question
            .split_whitespace()
            .filter(|w| w.len() >= 4)
            .take(4)
            .map(|w| w.to_lowercase()),
    );
    terms.dedup();

    // Similar past failures (FTS if available, else LIKE on the first term).
    type SimilarFailure = (
        String,
        Option<i64>,
        String,
        Option<String>,
        String,
        Option<String>,
    );
    let mut similar: Vec<SimilarFailure> = Vec::new();
    let exclude_id = failure.as_ref().map(|f| f.0).unwrap_or(-1);
    if !terms.is_empty() {
        let _ = memorywhale_cli::ensure_fts(&conn);
        let collect = |sql: &str, param: &str| -> Vec<SimilarFailure> {
            let mut out = Vec::new();
            if let Ok(mut stmt) = conn.prepare(sql) {
                if let Ok(rows) = stmt.query_map(params![param, exclude_id], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<i64>>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, Option<String>>(5)?,
                    ))
                }) {
                    out.extend(rows.flatten());
                }
            }
            out
        };
        // OR-match any term: one strong term is enough to surface history.
        let fts_or = terms
            .iter()
            .map(|t| format!("\"{}\"*", t.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" OR ");
        similar = collect(
            "SELECT argv_json, exit_code, stderr, cwd, created_at, agent FROM command_runs
             WHERE exit_code IS NOT NULL AND exit_code != 0 AND id != ?2
               AND id IN (SELECT rowid FROM command_fts WHERE command_fts MATCH ?1)
             ORDER BY id DESC LIMIT 3",
            &fts_or,
        );
        if similar.is_empty() {
            if let Some(t) = terms.first() {
                similar = collect(
                    "SELECT argv_json, exit_code, stderr, cwd, created_at, agent FROM command_runs
                     WHERE exit_code IS NOT NULL AND exit_code != 0 AND id != ?2
                       AND (stderr LIKE ?1 OR stdout LIKE ?1)
                     ORDER BY id DESC LIMIT 3",
                    &format!("%{t}%"),
                );
            }
        }
    }

    // Saved lessons matching any term.
    let mut lessons: Vec<(String, String)> = Vec::new();
    for t in &terms {
        if lessons.len() >= 3 {
            break;
        }
        if let Ok(mut stmt) = conn.prepare(
            "SELECT label, created_at FROM bookmarks
             WHERE approved = 1 AND status = 'active' AND label LIKE ?1 ORDER BY id DESC LIMIT 3",
        ) {
            if let Ok(rows) = stmt.query_map(params![format!("%{t}%")], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            }) {
                for row in rows.flatten() {
                    if !lessons.iter().any(|(l, _)| l == &row.0) {
                        lessons.push(row);
                    }
                }
            }
        }
    }
    lessons.truncate(3);

    // When did this exact command last succeed?
    let last_success: Option<String> = failure.as_ref().and_then(|f| {
        conn.query_row(
            "SELECT created_at FROM command_runs
             WHERE argv_json = ?1 AND exit_code = 0 ORDER BY id DESC LIMIT 1",
            params![f.1],
            |r| r.get(0),
        )
        .ok()
    });

    // ── assemble the prompt ──────────────────────────────────────────────
    let mut p = String::from(
        "Help me debug a terminal failure. Below is the failing command, its exact\n\
         output, and relevant history from my local memory (past attempts + lessons).\n\n",
    );
    if let Some((_, argv_json, cwd, exit_code, stderr, stdout, notes, created_at, agent)) = &failure
    {
        let argv: Vec<String> = serde_json::from_str(argv_json).unwrap_or_default();
        p.push_str("## The failure (just now)\n");
        p.push_str(&format!("Command:   {}\n", argv.join(" ")));
        p.push_str(&format!("Directory: {}\n", cwd.clone().unwrap_or_default()));
        let tags: Vec<&str> = notes
            .split_whitespace()
            .filter(|w| w.contains(':') && !w.starts_with("http"))
            .collect();
        if !tags.is_empty() {
            p.push_str(&format!("Machine:   {}\n", tags.join(" ")));
        }
        p.push_str(&format!("Exit code: {}\n", exit_code.unwrap_or(-1)));
        p.push_str(&format!("When:      {created_at}\n\n"));
        p.push_str(&format!(
            "Producing agent: {}\n\n",
            memorywhale_core::provenance::label(agent.as_deref())
        ));
        let err_blob = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        p.push_str(&format!("```\n{}\n```\n\n", cap_blob(err_blob, 4000)));
    }
    if !similar.is_empty() {
        p.push_str("## I've hit similar errors before\n");
        for (argv_json, code, stderr, cwd, at, agent) in &similar {
            let argv: Vec<String> = serde_json::from_str(argv_json).unwrap_or_default();
            p.push_str(&format!(
                "- `{}` (exit {}, {}, agent: {}, cwd {})\n  err: {}\n",
                argv.join(" "),
                code.unwrap_or(-1),
                at,
                memorywhale_core::provenance::label(agent.as_deref()),
                cwd.clone().unwrap_or_default(),
                tail(stderr, 200)
            ));
        }
        p.push('\n');
    }
    if !lessons.is_empty() {
        p.push_str("## Lessons I saved from past fixes\n");
        for (label, at) in &lessons {
            p.push_str(&format!("- ({at}): {label}\n"));
        }
        p.push('\n');
    }
    if let Some(ts) = &last_success {
        p.push_str("## What I've established\n");
        p.push_str(&format!("- This exact command last succeeded on {ts}\n\n"));
    }
    if include_session {
        if let Ok((id, transcript)) = conn.query_row(
            "SELECT id, transcript FROM sessions ORDER BY started_at DESC LIMIT 1",
            [],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        ) {
            let lines: Vec<&str> = transcript.lines().collect();
            let tail_lines = lines
                .iter()
                .rev()
                .take(60)
                .rev()
                .cloned()
                .collect::<Vec<_>>()
                .join("\n");
            p.push_str(&format!(
                "## Tail of my current session (#{id})\n```\n{}\n```\n\n",
                cap_blob(&tail_lines, 3000)
            ));
        }
    }
    if !question.is_empty() {
        p.push_str(&format!("## My question\n{question}\n\n"));
    }
    p.push_str(
        "Please: identify the root cause, tell me if this matches a saved lesson\n\
         above, and give the exact fix.\n",
    );

    // ── deliver ──────────────────────────────────────────────────────────
    let approx_tokens = p.chars().count() / 4;
    eprintln!(
        "mw: packaged {}{} similar failure(s), {} saved lesson(s){}",
        if failure.is_some() {
            "the last failure, "
        } else {
            ""
        },
        similar.len(),
        lessons.len(),
        if include_session {
            ", + session tail"
        } else {
            ""
        }
    );
    if preview {
        return print_preview(&p);
    }
    if copy_to_clipboard(&p) {
        let paste = if cfg!(target_os = "macos") {
            "Cmd-V"
        } else {
            "Ctrl-V"
        };
        eprintln!(
            "mw: ~{approx_tokens} tokens copied to clipboard — paste at {chat_url} ({paste})"
        );
        if !no_open {
            eprintln!("mw: opening {chat_url} …");
            open_url(&chat_url);
        }
    } else {
        eprintln!("mw: no clipboard tool found (clip/pbcopy/xclip/wl-copy) — printing instead:\n");
        println!("{p}");
    }
    Ok(())
}

/// Print a compact, token-budgeted digest of recent memory for an AI agent to
/// read: recent failed commands (with short error tails) and recent sessions.
/// `mw explain <id> [query text]` — the per-signal score breakdown for one
/// memory. The differentiator: not just *that* a memory ranks, but *why*
/// (recency, importance, reinforcement, and — when query text is supplied —
/// similarity / keyword overlap). Ids are the namespaced ids shown by
/// `mw search`.
fn explain_cmd(args: &[String]) -> Result<(), String> {
    let (scope, args) = Scope::take(args)?;
    let Some((id_arg, rest)) = args.split_first() else {
        return Err("usage: mw explain <id> [query text]".to_string());
    };
    let id: i64 = id_arg.parse().map_err(|_| {
        format!(
            "invalid id {id_arg:?}: expected a numeric memory id (see the ids from `mw search`)"
        )
    })?;
    let query_text = rest
        .iter()
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join(" ");

    // Same loader + engine the Recall panel and `mw search` use, so the
    // breakdown matches what ranking actually did. "now" is fixed here so
    // scoring stays deterministic.
    let conn = open_session_db()?;
    let now = Utc::now();
    let mems = memorywhale_core::sqlite::load_memories(&conn)
        .map_err(|e| format!("failed to load memories for explain: {e}"))?;
    let mems = memorywhale_cli::scope_memories(
        &conn,
        mems,
        scope.project.as_deref(),
        None,
        scope.machine.as_deref(),
        scope.cutoff(now),
    )
    .map_err(|e| format!("failed to apply memory scope: {e}"))?;
    let engine = memorywhale_core::engine::BuiltinEngine::new(mems).with_store_context(&conn);
    let mut q = memorywhale_core::Query::new(&query_text, now);
    let tags = scope.task_tags();
    if !tags.is_empty() {
        q = q.with_task(tags);
    }
    match engine.explain(id, &q) {
        Some(sm) => {
            print!("{}", sm.explain());
            Ok(())
        }
        None => Err(format!(
            "no memory with id {id} (list ids with `mw search`)"
        )),
    }
}

/// Load every memory keyed by its namespaced id — used to validate link targets
/// and to render neighbor text.
fn memory_map(
    conn: &rusqlite::Connection,
) -> Result<std::collections::HashMap<i64, memorywhale_core::Memory>, String> {
    Ok(memorywhale_core::sqlite::load_memories(conn)
        .map_err(|e| format!("failed to load memories for links: {e}"))?
        .into_iter()
        .map(|m| (m.id, m))
        .collect())
}

fn parse_link_id(arg: &str) -> Result<i64, String> {
    arg.parse().map_err(|_| {
        format!("invalid id {arg:?}: expected a numeric memory id (see the ids from `mw search`)")
    })
}

/// `mw link <a> <b> [rel:<type>]` — create a typed edge between two memories.
fn link_cmd(args: &[String]) -> Result<(), String> {
    let rel = args
        .iter()
        .find_map(|a| a.strip_prefix("rel:"))
        .filter(|r| !r.is_empty())
        .unwrap_or("related");
    let ids: Vec<&String> = args.iter().filter(|a| !a.starts_with("rel:")).collect();
    let (a, b) = match ids.as_slice() {
        [a, b] => (parse_link_id(a)?, parse_link_id(b)?),
        _ => return Err("usage: mw link <a> <b> [rel:<type>]".to_string()),
    };
    let conn = open_session_db()?;
    let known = memory_map(&conn)?;
    for id in [a, b] {
        if !known.contains_key(&id) {
            return Err(format!(
                "no memory with id {id} (list ids with `mw search`)"
            ));
        }
    }
    let added = memorywhale_cli::add_link(&conn, a, b, rel, &Utc::now().to_rfc3339())?;
    if added {
        println!("mw: linked #{a} -> #{b} [{rel}]");
    } else {
        println!("mw: #{a} -> #{b} [{rel}] already linked");
    }
    Ok(())
}

/// `mw unlink <a> <b> [rel:<type>]` — remove edge(s) between two memories.
fn unlink_cmd(args: &[String]) -> Result<(), String> {
    let rel = args.iter().find_map(|a| a.strip_prefix("rel:"));
    let ids: Vec<&String> = args.iter().filter(|a| !a.starts_with("rel:")).collect();
    let (a, b) = match ids.as_slice() {
        [a, b] => (parse_link_id(a)?, parse_link_id(b)?),
        _ => return Err("usage: mw unlink <a> <b> [rel:<type>]".to_string()),
    };
    let conn = open_session_db()?;
    let removed = memorywhale_cli::remove_link(&conn, a, b, rel)?;
    if removed == 0 {
        return Err(format!("no link #{a} -> #{b} to remove"));
    }
    println!("mw: unlinked #{a} -> #{b} ({removed} edge(s))");
    Ok(())
}

/// `mw links <id>` — show a memory's neighbors (both directions).
fn links_cmd(args: &[String]) -> Result<(), String> {
    let id = match args {
        [id] => parse_link_id(id)?,
        _ => return Err("usage: mw links <id>".to_string()),
    };
    let conn = open_session_db()?;
    let map = memory_map(&conn)?;
    if !map.contains_key(&id) {
        return Err(format!(
            "no memory with id {id} (list ids with `mw search`)"
        ));
    }
    let links = memorywhale_cli::neighbors(&conn, id)?;
    if links.is_empty() {
        println!("mw: no links for #{id}");
        return Ok(());
    }
    println!("# links for #{id}\n");
    for l in links {
        let arrow = if l.outgoing { "->" } else { "<-" };
        let text = map
            .get(&l.other_id)
            .map(|m| m.text.chars().take(70).collect::<String>())
            .unwrap_or_else(|| "(memory no longer present)".to_string());
        println!("  {arrow} #{} [{}] {}", l.other_id, l.relation, text);
    }
    Ok(())
}

/// A read-only snapshot of the store that drives the pet's mood.
struct PetSnapshot {
    total: usize,
    /// Days since the most recently used memory (999 if the store is empty).
    days: i64,
    links: i64,
    expired: i64,
}

fn pet_snapshot(conn: &rusqlite::Connection) -> Result<PetSnapshot, String> {
    let mems = memorywhale_core::sqlite::load_memories(conn)
        .map_err(|e| format!("failed to load memories for pet: {e}"))?;
    let total = mems.len();
    let now = Utc::now();
    let days = mems
        .iter()
        .map(|m| (now - m.last_used).num_days())
        .min()
        .unwrap_or(999);
    let links = conn
        .query_row("SELECT COUNT(*) FROM memory_links", [], |r| r.get(0))
        .unwrap_or(0);
    let expired = conn
        .query_row(
            "SELECT COUNT(*) FROM bookmarks WHERE status = 'expired'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    Ok(PetSnapshot {
        total,
        days,
        links,
        expired,
    })
}

/// Render one frame of the whale. `tick` animates the swim/spout/blink; pass 0
/// for a still snapshot.
fn pet_frame(s: &PetSnapshot, tick: u64) -> String {
    // Colors, unless NO_COLOR is set.
    let color = std::env::var_os("NO_COLOR").is_none();
    let (b, g, y, dim, r) = if color {
        (
            "\x1b[38;5;27m",
            "\x1b[38;5;36m",
            "\x1b[33m",
            "\x1b[2m",
            "\x1b[0m",
        )
    } else {
        ("", "", "", "", "")
    };

    let blink = tick % 6 == 5;
    let (mood, eye) = if s.total == 0 {
        ("hungry", if blink { "- -" } else { "· ·" })
    } else if s.days <= 1 {
        ("well-fed", if blink { "- -" } else { "^ ^" })
    } else if s.days <= 7 {
        ("content", if blink { "- -" } else { "o o" })
    } else {
        ("sleepy", "- -")
    };
    // Digesting after a sweep: a spout puff when there are expired memories.
    let spouting = tick.is_multiple_of(4) && (s.days <= 7 || s.expired > 0);
    let spout = if spouting {
        format!("{g}~*~{r}")
    } else {
        "   ".to_string()
    };
    let swim = " ".repeat((tick % 12) as usize);
    let last = if s.days <= 1 {
        "today".to_string()
    } else if s.days < 999 {
        format!("{}d ago", s.days)
    } else {
        "never".to_string()
    };

    format!(
        "\n  {y}MemoryWhale{r} {dim}·{r} {g}{mood}{r}   {dim}🧠 {} · 🔗 {} · 🕐 {last}{r}\n\n\
         {swim}   {spout}\n\
         {swim} {b}.-\"\"\"-.{r}\n\
         {swim}{b}.'  {eye}   `.{r}\n\
         {swim}{b}|   \\_/   |{r}\n\
         {swim} {b}`.,___,.'{r}\n\
         {g}~^~^~^~^~^~^~^~^~^~^~^~^~^~{r}\n",
        s.total, s.links,
    )
}

/// `mw pet [--watch]` — a whale whose mood reflects your memory store.
/// One-shot by default; `--watch` animates it (Ctrl-C to stop). Read-only.
fn pet_cmd(args: &[String]) -> Result<(), String> {
    let conn = open_session_db()?;
    if args.iter().any(|a| a == "--watch") {
        use std::io::Write;
        let mut snap = pet_snapshot(&conn)?;
        let mut tick: u64 = 0;
        loop {
            if tick.is_multiple_of(10) {
                snap = pet_snapshot(&conn)?; // refresh the store every ~2.5s
            }
            print!("\x1b[2J\x1b[H{}", pet_frame(&snap, tick));
            let _ = std::io::stdout().flush();
            thread::sleep(Duration::from_millis(250));
            tick += 1;
        }
    }
    println!("{}", pet_frame(&pet_snapshot(&conn)?, 0));
    Ok(())
}

/// Delphin 0.4.0 added `--memorywhale` (turns through `mw turns`, live hints).
const DELPHIN_MIN: (u64, u64, u64) = (0, 4, 0);

fn integrate_delphin() -> Result<(), String> {
    let out = std::process::Command::new("delphin")
        .arg("--version")
        .output();
    let version = match out {
        Err(_) => {
            return Err("delphin is not on PATH; install it with \
                 `brew install wuisabel-gif/delphin/delphin` or `cargo install delphin`"
                .into())
        }
        Ok(out) => parse_version(&String::from_utf8_lossy(&out.stdout)),
    };
    match version {
        Some(v) if v >= DELPHIN_MIN => {
            println!("Delphin {}.{}.{} found.", v.0, v.1, v.2);
            println!(
                "Run your agent through it to record the conversation here and get live hints:"
            );
            println!("  delphin --memorywhale -- claude");
            println!("To make it the default, add `memorywhale = true` to Delphin's config.toml.");
            Ok(())
        }
        _ => Err(format!(
            "Delphin {}.{}.{} or newer is needed for --memorywhale; upgrade with \
             `brew upgrade delphin` or `cargo install delphin`",
            DELPHIN_MIN.0, DELPHIN_MIN.1, DELPHIN_MIN.2
        )),
    }
}

/// First `x.y.z` in `text`, e.g. from "delphin 0.4.0".
fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    text.split_whitespace().find_map(|word| {
        let mut parts = word.trim_start_matches('v').split('.');
        let v = (
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
        );
        Some(v)
    })
}

fn hint_cmd(args: &[String]) -> Result<(), String> {
    let line = args
        .iter()
        .filter(|a| *a != "--")
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");
    if line.trim().is_empty() {
        return Err("usage: mw hint <error line>".into());
    }
    if !database_path()?.exists() {
        return Ok(());
    }
    if let Some(hint) = memorywhale_cli::error_hint(&open_session_db()?, &line)? {
        println!("{hint}");
    }
    Ok(())
}

/// Read JSON lines `{"direction","text","verdict"?,"group"?}` from stdin until
/// EOF. A bad line is reported and skipped so one glitch never ends a session.
fn turns_cmd(args: &[String]) -> Result<(), String> {
    let mut session: Option<String> = None;
    let mut cwd: Option<String> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--session" => session = iter.next().cloned(),
            "--cwd" => cwd = iter.next().cloned(),
            other => return Err(format!("unexpected argument {other:?}; run mw --help")),
        }
    }
    let session = session.ok_or("mw turns requires --session <id>")?;
    let gate = memorywhale_cli::capture_rule_for(cwd.as_deref());
    let conn = if gate.mode.stores_anything() {
        Some(open_session_db()?)
    } else {
        eprintln!(
            "mw turns: capture is off here ({}); not recording",
            gate.source
        );
        None
    };
    #[derive(serde::Deserialize)]
    struct Turn {
        direction: String,
        text: String,
        verdict: Option<String>,
        group: Option<i64>,
    }
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| format!("reading turns: {e}"))?;
        let Some(conn) = &conn else { continue };
        if line.trim().is_empty() {
            continue;
        }
        let result = serde_json::from_str::<Turn>(&line)
            .map_err(|e| format!("bad turn: {e}"))
            .and_then(|t| {
                memorywhale_cli::record_turn(
                    conn,
                    &session,
                    cwd.as_deref(),
                    &t.direction,
                    t.verdict.as_deref(),
                    &t.text,
                    t.group,
                )
            });
        if let Err(e) = result {
            eprintln!("mw turns: {e}");
        }
    }
    Ok(())
}

fn parse_context_args(args: &[String]) -> Result<(Option<String>, bool, i64), String> {
    let mut project: Option<String> = None;
    let mut last_error = false;
    let mut limit: i64 = 8;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--last-error" => last_error = true,
            "--limit" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "--limit requires a number".to_string())?;
                limit = value
                    .parse()
                    .map_err(|_| "--limit requires a number".to_string())?;
                if limit < 0 {
                    return Err("--limit must be a non-negative integer".to_string());
                }
            }
            other if other.starts_with("project:") => project = Some(other.to_string()),
            other => return Err(format!("unexpected argument {other:?}; run mw --help")),
        }
    }
    Ok((project, last_error, limit))
}

fn context_cmd(args: &[String]) -> Result<(), String> {
    // A PR handoff is standalone: never mix unrelated local command history
    // into evidence selected for another repository.
    if args.first().is_some_and(|arg| arg == "--github-pr") {
        let [_, selector] = args else {
            return Err("usage: mw context --github-pr owner/repo#number[@full-head-sha]".into());
        };
        let path = database_path()?;
        if !path.exists() {
            return Err("No local database. Run mw github import-pr <number> first.".into());
        }
        let conn = memorywhale_cli::storage::open_read_only(&path)?;
        println!("{}", memorywhale_cli::github::handoff(&conn, selector)?);
        return Ok(());
    }
    let (project, last_error, limit) = parse_context_args(args)?;
    let like = project.as_ref().map(|p| format!("%{p}%"));
    let conn = open_session_db()?;

    // One-line tail of the most useful error text, length-capped for token budget.
    let tail = |text: &str, max: usize| -> String {
        let t = text.trim();
        let t = t
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or(t)
            .trim();
        let chars: Vec<char> = t.chars().collect();
        if chars.len() > max {
            format!("…{}", chars[chars.len() - max..].iter().collect::<String>())
        } else {
            t.to_string()
        }
    };

    if let Some(p) = &project {
        println!("# MemoryWhale context ({p})\n");
    } else {
        println!("# MemoryWhale context\n");
    }

    // Failed commands are the highest-signal thing for a debugging agent.
    let mut stmt = conn
        .prepare(
            "SELECT argv_json, cwd, exit_code, stderr, notes, created_at, agent
             FROM command_runs
             WHERE (exit_code IS NOT NULL AND exit_code != 0)
               AND (?1 IS NULL OR notes LIKE ?1)
             ORDER BY id DESC LIMIT ?2",
        )
        .map_err(|err| format!("failed to prepare context query: {err}"))?;
    let rows = stmt
        .query_map(
            params![like.as_deref(), if last_error { 1 } else { limit }],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, Option<String>>(6)?,
                ))
            },
        )
        .map_err(|err| format!("failed to read command runs: {err}"))?;

    let mut any = false;
    println!("## Recent failed commands");
    for row in rows {
        let (argv_json, cwd, exit_code, stderr, notes, created_at, agent) =
            row.map_err(|err| format!("row error: {err}"))?;
        let argv: Vec<String> = serde_json::from_str(&argv_json).unwrap_or_default();
        any = true;
        println!(
            "- `{}` (exit {}, {}, agent: {})\n  cwd: {}\n  err: {}{}",
            argv.join(" "),
            exit_code.unwrap_or(-1),
            created_at,
            memorywhale_core::provenance::label(agent.as_deref()),
            cwd.unwrap_or_default(),
            tail(&stderr, 200),
            if notes.trim().is_empty() {
                String::new()
            } else {
                format!("\n  note: {}", tail(&notes, 160))
            }
        );
    }
    if !any {
        println!("(none)");
    }

    if last_error {
        // Outcome history for the single failure we just printed: how often this
        // exact error has recurred, and whether it ever resolved. This is the
        // evidence-grounded answer to "have I seen this before, and did the fix
        // work" — computed from observed exit codes, not remembered claims.
        if let Ok(Some((argv_json, stderr))) = conn.query_row(
            "SELECT argv_json, stderr FROM command_runs
             WHERE exit_code IS NOT NULL AND exit_code != 0
             ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok(Some((r.get::<_, String>(0)?, r.get::<_, String>(1)?))),
        ) {
            if let Some(fp) = memorywhale_cli::error_fingerprint(
                &memorywhale_cli::program_stem_for_failure(&argv_json, &stderr),
                &stderr,
            ) {
                if let Ok(insight) = memorywhale_cli::error_insight(&conn, &fp) {
                    println!("\n## This error");
                    println!("{}", insight.summary());
                    let line = stderr.lines().find(|l| !l.trim().is_empty());
                    // A saved lesson is what someone concluded: it leads, as
                    // in agent notes, and stands in for a missing fix command.
                    let lesson = line.and_then(|line| {
                        memorywhale_cli::matching_lesson(
                            &conn,
                            &memorywhale_cli::program_stem_for_failure(&argv_json, &stderr),
                            line,
                        )
                    });
                    if let Some((label, when)) = &lesson {
                        println!(
                            "Saved lesson ({}): {label}",
                            memorywhale_cli::relative_age(when)
                        );
                    }
                    if let Ok(Some(hint)) = line
                        .map(|line| memorywhale_cli::error_hint(&conn, line))
                        .unwrap_or(Ok(None))
                    {
                        if lesson.is_none() || !hint.ends_with("no fix recorded yet") {
                            println!("Recall: {hint}");
                        }
                    }
                    if lesson.is_none() && insight.occurrences > 1 && insight.resolutions == 0 {
                        println!("No recorded fix yet — once you resolve it, run `mw remember \"<the fix>\"`.");
                    }
                }
            }
        }
        return Ok(());
    }

    // A few recent sessions, for the "what was I doing" picture.
    let mut stmt = conn
        .prepare(
            "SELECT id, notes, started_at, byte_count
             FROM sessions
             WHERE ?1 IS NULL OR notes LIKE ?1
             ORDER BY id DESC LIMIT ?2",
        )
        .map_err(|err| format!("failed to prepare session query: {err}"))?;
    let rows = stmt
        .query_map(params![like.as_deref(), limit], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(|err| format!("failed to read sessions: {err}"))?;
    println!("\n## Recent sessions");
    let mut any = false;
    for row in rows {
        let (id, notes, started_at, byte_count) = row.map_err(|err| format!("row error: {err}"))?;
        any = true;
        println!(
            "- #{id} {started_at} ({byte_count} bytes){}  — replay with `mw show {id}`",
            if notes.trim().is_empty() {
                String::new()
            } else {
                format!(": {}", tail(&notes, 160))
            }
        );
    }
    if !any {
        println!("(none)");
    }

    // Remembered lessons (`mw mark` / `mw remember`) — conclusions worth an
    // agent seeing before it re-derives them from scratch.
    let mut stmt = conn
        .prepare(
            "SELECT label, created_at FROM bookmarks
             WHERE approved = 1 AND status = 'active'
               AND (?1 IS NULL OR label LIKE ?1)
             ORDER BY id DESC LIMIT ?2",
        )
        .map_err(|err| format!("failed to prepare notes query: {err}"))?;
    let rows = stmt
        .query_map(params![like.as_deref(), limit], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map_err(|err| format!("failed to read notes: {err}"))?;
    println!("\n## Remembered lessons");
    let mut any = false;
    for row in rows {
        let (label, created_at) = row.map_err(|err| format!("row error: {err}"))?;
        any = true;
        println!("- {created_at}: {}", tail(&label, 200));
    }
    if !any {
        println!("(none)");
    }
    Ok(())
}

fn github_cmd(args: &[String]) -> Result<(), String> {
    match args {
        [subcommand, number] if subcommand == "context" => {
            let number = number
                .parse::<u64>()
                .map_err(|_| format!("invalid pull request number {number:?}"))?;
            let context = memorywhale_cli::github::context(number)?;
            print!("{context}");
            if !context.ends_with('\n') {
                println!();
            }
            Ok(())
        }
        [subcommand, number, rest @ ..] if subcommand == "import-pr" && (rest.is_empty() || rest == ["--metadata-only"]) => {
            let number = number.parse::<u64>().map_err(|_| "invalid pull request number")?;
            let saved = memorywhale_cli::github::import_pr(number, open_session_db)?;
            println!("mw: saved {saved}");
            Ok(())
        }
        [cmd,a,b] if cmd=="compare"=>{
            let conn=memorywhale_cli::storage::open_read_only(&database_path()?)?;
            print!("{}",memorywhale_cli::github::compare_ci(&conn,a,b)?);
            Ok(())
        }
        [cmd,..] if cmd=="compare"=>Err("usage: mw github compare owner/repo#number@old-sha owner/repo#number@new-sha".into()),
        [cmd, selector, yes] if cmd=="delete" && yes=="--yes" => {
            let path=database_path()?;
            let mut db=Connection::open_with_flags(path,rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(|e|e.to_string())?;
            memorywhale_cli::github::delete_snapshot(&mut db,selector)?;
            println!("Deleted one local GitHub snapshot.");
            Ok(())
        }
        [cmd,..] if cmd=="delete"=>Err("usage: mw github delete owner/repo#number[@full-head-sha] --yes".into()),
        [subcommand, query] if subcommand == "search" => {
            let path = database_path()?;
            if !path.exists() {
                println!("No imported pull requests.");
                return Ok(());
            }
            let conn = memorywhale_cli::storage::open_read_only(&path)?;
            println!("{}", memorywhale_cli::github::search(&conn, query)?);
            Ok(())
        }
        [subcommand] if subcommand == "context" => {
            Err("usage: mw github context <pull-request-number>".to_string())
        }
        _ => Err(
            "usage: mw github context <pull-request-number>\n         reads metadata, CI checks, and reviews without storing them\n       mw github import-pr <number> [--metadata-only]\n       mw github search <text>"
                .to_string(),
        ),
    }
}

/// Self-check the install so a confused user (or agent) can see what's wrong.
/// `mw recall`: the notes and warnings agents were shown, newest first, with
/// the exact text and the outcome read back from later runs.
fn recall_cmd(args: &[String]) -> Result<(), String> {
    let mut limit = 20usize;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--limit" => {
                i += 1;
                limit = args
                    .get(i)
                    .and_then(|v| v.parse().ok())
                    .ok_or("--limit needs a number")?;
            }
            other => {
                return Err(format!(
                    "unknown option {other:?}; usage: mw recall [--limit N]"
                ))
            }
        }
        i += 1;
    }
    let conn = open_session_db()?;
    let stats = memorywhale_cli::recall_stats(&conn);
    println!(
        "Recall: {} notes shown ({} followed, {} worked), {} warnings before a command ({} then passed).",
        stats.shown, stats.followed, stats.worked, stats.warnings, stats.warned_then_passed
    );
    let events = memorywhale_cli::recall_history(&conn, limit)?;
    if events.is_empty() {
        println!("No notes or warnings yet. They appear when an agent hits an error MemoryWhale has a lesson or a fix for.");
        return Ok(());
    }
    for e in events {
        println!(
            "\n#{}  {:<7}  {:<12} {}  {}",
            e.id,
            e.kind,
            memorywhale_cli::relative_age(&e.at),
            e.agent.as_deref().unwrap_or("terminal"),
            e.cwd.as_deref().unwrap_or("")
        );
        println!("     command: {}", e.command);
        println!(
            "     said:    {}",
            e.text
                .as_deref()
                .unwrap_or("(text not recorded before 0.23)")
        );
        println!("     outcome: {}", e.outcome);
    }
    Ok(())
}

// Only stable IDs and statuses cross the JSON boundary. Human diagnostics can
// include local paths and arbitrary error messages.
#[derive(Default)]
struct DoctorReport {
    checks: std::collections::BTreeMap<&'static str, &'static str>,
    json: bool,
}

impl DoctorReport {
    fn record(&mut self, id: &'static str, status: &'static str, detail: String) {
        self.checks.insert(id, status);
        if !self.json {
            let label = match id {
                "data_dir" => "data dir",
                "auto_record" => "auto-record",
                "recall_notes" => "recall notes",
                _ => id,
            };
            let marker = if status == "ok" { "ok  " } else { "WARN" };
            println!("  {marker} {label}: {detail}");
        }
    }

    fn ok(&mut self, id: &'static str, detail: String) {
        self.record(id, "ok", detail);
    }

    fn warn(&mut self, id: &'static str, detail: String) {
        self.record(id, "warn", detail);
    }
}

fn doctor(json: bool) -> Result<(), String> {
    let mut report = DoctorReport {
        json,
        ..Default::default()
    };
    if !json {
        println!("MemoryWhale doctor\n");
    }

    // Data dir writable?
    match memorywhale_dir() {
        Ok(dir) => {
            let writable = fs::create_dir_all(&dir).is_ok() && {
                use std::io::Write;
                let probe = dir.join(format!(".doctor-write-test-{}", std::process::id()));
                if let Ok(mut file) = fs::File::create_new(&probe) {
                    let written = file.write_all(b"ok").is_ok();
                    drop(file);
                    let _ = fs::remove_file(&probe);
                    written
                } else {
                    false
                }
            };
            if writable {
                report.ok("data_dir", dir.display().to_string());
            } else {
                report.warn("data_dir", format!("{} (not writable)", dir.display()));
            }
        }
        Err(err) => report.warn("data_dir", err),
    }

    // Database opens + row counts.
    match open_session_db() {
        Ok(conn) => {
            let count = |table: &str| -> i64 {
                conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                    .unwrap_or(-1)
            };
            report.ok(
                "database",
                format!(
                    "{} sessions, {} command runs, {} bookmarks",
                    count("sessions"),
                    count("command_runs"),
                    count("bookmarks")
                ),
            );
        }
        Err(err) => report.warn("database", err),
    }

    // `script` is required for `mw` session recording; on Windows, ConPTY.
    if cfg!(windows) {
        #[cfg(windows)]
        match memorywhale_cli::conpty::check() {
            Ok(()) => report.ok(
                "recording",
                format!(
                    "pseudo-console available; `mw` records {} (change with --shell)",
                    memorywhale_cli::conpty::default_shell()
                ),
            ),
            Err(err) => report.warn("recording", err),
        }
    } else {
        match Command::new("script").arg("--version").output() {
            Ok(_) => report.ok("recording", "`script` is available".to_string()),
            Err(_) => report.warn(
                "recording",
                "`script` not found — session recording needs util-linux/bsdutils `script`"
                    .to_string(),
            ),
        }
    }

    // Global hook status.
    let (enabled, wired) = global_enabled_and_wired();
    if global_capture() == GlobalCapture::PowerShellHooks {
        if enabled && wired {
            report.ok(
                "auto_record",
                "always-on PowerShell capture is wired into your profile".to_string(),
            );
        } else {
            report.warn("auto_record",
                format!(
                    "off (hook script: {enabled}, profile wired: {wired}) — run `mw global on` to enable"
                ),
            );
        }
    } else if enabled && wired {
        report.ok("auto_record", "on and wired into your shell".to_string());
    } else {
        report.warn(
            "auto_record",
            format!("off (enabled: {enabled}, wired: {wired}) — run `mw global on` to enable"),
        );
    }

    let mcp_binary = sibling_binary("mw-mcp");
    let mut mcp_stdio_ok = false;
    match probe_mcp_server(&mcp_binary, &[], Duration::from_secs(2)) {
        Ok(probe) => {
            let expected = [
                "recent_errors",
                "search_memory",
                "get_context",
                "remember",
                "similar_failures",
                "stats",
            ];
            let missing: Vec<&str> = expected
                .iter()
                .copied()
                .filter(|name| !probe.tools.iter().any(|tool| tool == name))
                .collect();
            if missing.is_empty() {
                mcp_stdio_ok = true;
                report.ok(
                    "mcp",
                    format!(
                        "mw-mcp negotiated protocol {}; advertised {} tools",
                        probe.protocol_version,
                        probe.tools.len()
                    ),
                );
            } else {
                report.warn("mcp",
                    format!(
                        "mw-mcp is missing expected tools: {}; reinstall the matching mw-mcp binary",
                        missing.join(", ")
                    ),
                );
            }
        }
        Err(err) => report.warn("mcp", mcp_remediation(&err)),
    }

    let conn = open_session_db().ok();
    let feedback = if env::var("MEMORYWHALE_HOOK_FEEDBACK").is_ok_and(|v| v == "0") {
        "off (MEMORYWHALE_HOOK_FEEDBACK=0)".to_string()
    } else {
        let stats = conn
            .as_ref()
            .map(memorywhale_cli::recall_stats)
            .unwrap_or_default();
        let mut line = if stats.shown == 0 {
            "on: agents with capture hooks get a note when a past fix is known; none shown yet"
                .to_string()
        } else {
            format!(
                "on: {} shown to agents, {} followed, {} worked",
                stats.shown, stats.followed, stats.worked
            )
        };
        if stats.warnings > 0 {
            line.push_str(&format!(
                "; {} warned before a command, {} then passed",
                stats.warnings, stats.warned_then_passed
            ));
        }
        if stats.stopped > 0 {
            line.push_str(&format!(
                "; {} stopped before running, {} then passed",
                stats.stopped, stats.stopped_then_passed
            ));
        }
        line
    };
    report.ok("recall_notes", feedback);
    // Agent-written lessons do nothing until someone reviews them.
    // A store with no commands answers no search; point at the quickest fill.
    let empty = conn.as_ref().is_some_and(|conn| {
        conn.query_row("SELECT NOT EXISTS(SELECT 1 FROM command_runs)", [], |r| {
            r.get(0)
        })
        .unwrap_or(false)
    });
    if empty && default_shell_history().is_some() {
        report.warn("history",
            "no commands recorded yet; `mw import --shell-history` adds your shell history so search has something to find".to_string(),
        );
    }
    let pending = conn
        .as_ref()
        .and_then(|conn| memorywhale_cli::pending_agent_notes(conn).ok())
        .map_or(0, |notes| notes.len());
    if pending > 0 {
        report.warn(
            "lessons",
            format!("{pending} waiting for review; run `mw memory pending`"),
        );
    }

    if json {
        let integrations = memorywhale_cli::integrate::doctor_json(mcp_stdio_ok, conn.as_ref());
        println!(
            "{}",
            serde_json::json!({"checks": report.checks, "integrations": integrations})
        );
    } else {
        print!(
            "{}",
            memorywhale_cli::integrate::render_doctor_reports(mcp_stdio_ok, conn.as_ref())
        );
    }

    Ok(())
}

/// Read-only capture diagnosis; the probe uses a private temporary store.
fn capture_doctor() -> Result<(), String> {
    println!("MemoryWhale capture doctor (isolated dry run)\n");
    let normal_dir = memorywhale_dir().ok();
    let (enabled, wired) = global_enabled_and_wired();
    println!(
        "  {} config: {}",
        if normal_dir.is_some() { "ok  " } else { "WARN" },
        normal_dir
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "unavailable".into())
    );
    println!(
        "  {} hook: enabled={}, shell-wired={} (read-only)",
        if enabled || wired { "ok  " } else { "WARN" },
        enabled,
        wired
    );
    let root = env::temp_dir().join(format!("memorywhale-capture-doctor-{}", std::process::id()));
    fs::create_dir_all(&root).map_err(|e| format!("create isolated directory: {e}"))?;
    let previous = env::var_os("MEMORYWHALE_DATA_DIR");
    unsafe {
        env::set_var("MEMORYWHALE_DATA_DIR", &root);
    }
    let synthetic =
        memorywhale_cli::remember::remember_command(memorywhale_cli::remember::CommandRecord {
            cwd: Some(env::current_dir().unwrap_or_default().display().to_string()),
            exit_code: Some(0),
            stdout: "capture-doctor synthetic".into(),
            stderr: String::new(),
            notes: "isolated capture doctor probe".into(),
            command_parts: vec!["true".into()],
            capture_kind: "doctor-synthetic".into(),
            agent: None,
        });
    if let Some(value) = previous {
        unsafe {
            env::set_var("MEMORYWHALE_DATA_DIR", value);
        }
    } else {
        unsafe {
            env::remove_var("MEMORYWHALE_DATA_DIR");
        }
    }
    let _ = fs::remove_dir_all(&root);
    match synthetic {
        Ok(Some(id)) => {
            println!("  ok   store: isolated SQLite accepted synthetic record #{id}");
            println!("  ok   receipt: synthetic record was acknowledged");
            println!("  ok   last-record: isolated probe returned #{id}");
            println!("  ok   fresh-synthetic: capture path is writable end-to-end");
        }
        Ok(None) => println!("  WARN fresh-synthetic: capture path returned no record"),
        Err(err) => println!("  WARN store: isolated synthetic record failed: {err}"),
    }
    println!("  INFO last-record: normal store was not inspected (isolated mode)");
    Ok(())
}

fn mcp_remediation(error: &str) -> String {
    let action = if error.contains("unavailable") {
        "install MemoryWhale or ensure the sibling mw-mcp binary is executable"
    } else if error.contains("timed out") {
        "check that mw-mcp is not hung and reinstall the matching binary"
    } else if error.contains("protocolVersion") {
        "reinstall a compatible mw-mcp binary"
    } else if error.contains("tools") {
        "reinstall MemoryWhale and verify the six tools are advertised"
    } else {
        "run mw-mcp directly and reinstall it if the protocol error persists"
    };
    format!("{error}; next step: {action}")
}

const MAX_MCP_LINE_BYTES: usize = 64 * 1024;
const MAX_MCP_LINES: usize = 128;
const CURRENT_MCP_PROTOCOL: &str = "2026-07-28";
const LEGACY_MCP_PROTOCOLS: [&str; 2] = ["2025-11-25", "2024-11-05"];

#[derive(Debug, PartialEq, Eq)]
struct McpProbe {
    protocol_version: String,
    tools: Vec<String>,
}

/// Probe a local MCP server without calling a tool. The child is killed on
/// timeout or malformed output, so `mw doctor` cannot hang on a broken server.
fn probe_mcp_server<C: AsRef<std::ffi::OsStr>>(
    command: C,
    args: &[String],
    timeout: Duration,
) -> Result<McpProbe, String> {
    let command_name = command.as_ref().to_string_lossy().into_owned();
    let mut child = Command::new(command)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|err| format!("mw-mcp unavailable ({command_name}): {err}"))?;
    let stdin = match child.stdin.take() {
        Some(stdin) => stdin,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            return Err("mw-mcp stdin unavailable".to_string());
        }
    };
    let stdout = match child.stdout.take() {
        Some(stdout) => stdout,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            return Err("mw-mcp stdout unavailable".to_string());
        }
    };
    let (tx, rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let result = run_mcp_probe(stdin, stdout);
        let _ = tx.send(result);
    });
    match rx.recv_timeout(timeout) {
        Ok(result) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = worker.join();
            result
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(format!(
                "timed out after {}ms waiting for MCP discovery/tools list",
                timeout.as_millis()
            ))
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = worker.join();
            Err("probe reader exited without a result".to_string())
        }
    }
}

fn run_mcp_probe<W: Write, R: Read>(mut stdin: W, stdout: R) -> Result<McpProbe, String> {
    let discover = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "server/discover",
        "params": {
            "_meta": mcp_request_meta()
        }
    });
    writeln!(stdin, "{discover}")
        .and_then(|_| stdin.flush())
        .map_err(|err| format!("mw-mcp probe write failed: {err}"))?;
    let mut reader = std::io::BufReader::new(stdout);
    let discovery = read_mcp_response(&mut reader, 1)?;

    let (protocol_version, tools_id, tools_params) = match validate_discover_result(&discovery) {
        Ok(()) => (
            CURRENT_MCP_PROTOCOL.to_string(),
            2,
            serde_json::json!({"_meta": mcp_request_meta()}),
        ),
        Err(_error) if is_legacy_discovery_response(&discovery) => {
            let initialize = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "initialize",
                "params": {
                    "protocolVersion": LEGACY_MCP_PROTOCOLS[0],
                    "capabilities": {},
                    "clientInfo": {
                        "name": "memorywhale-doctor",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            });
            writeln!(stdin, "{initialize}")
                .and_then(|_| stdin.flush())
                .map_err(|err| format!("mw-mcp legacy initialize write failed: {err}"))?;
            let initialized = read_mcp_response(&mut reader, 2)?;
            let negotiated = validate_initialize_result(&initialized)?;
            let notification = serde_json::json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized",
                "params": {}
            });
            writeln!(stdin, "{notification}")
                .and_then(|_| stdin.flush())
                .map_err(|err| format!("mw-mcp initialized notification failed: {err}"))?;
            (negotiated, 3, serde_json::json!({}))
        }
        Err(error) => return Err(error),
    };
    let tools = serde_json::json!({
        "jsonrpc": "2.0",
        "id": tools_id,
        "method": "tools/list",
        "params": tools_params
    });
    writeln!(stdin, "{tools}")
        .and_then(|_| stdin.flush())
        .map_err(|err| format!("mw-mcp tools/list write failed: {err}"))?;
    let tools_response = read_mcp_response(&mut reader, tools_id)?;
    reject_mcp_error(&tools_response, tools_id)?;
    if protocol_version == CURRENT_MCP_PROTOCOL
        && tools_response
            .pointer("/result/resultType")
            .and_then(serde_json::Value::as_str)
            != Some("complete")
    {
        return Err("tools/list result is missing resultType=complete".to_string());
    }
    let tools = tools_response
        .pointer("/result/tools")
        .and_then(|value| value.as_array())
        .ok_or_else(|| "tools/list response did not contain result.tools".to_string())?;
    Ok(McpProbe {
        protocol_version,
        tools: tools
            .iter()
            .filter_map(|tool| tool.get("name").and_then(|value| value.as_str()))
            .map(str::to_string)
            .collect(),
    })
}

fn mcp_request_meta() -> serde_json::Value {
    serde_json::json!({
        "io.modelcontextprotocol/protocolVersion": CURRENT_MCP_PROTOCOL,
        "io.modelcontextprotocol/clientInfo": {
            "name": "memorywhale-doctor",
            "version": env!("CARGO_PKG_VERSION")
        },
        "io.modelcontextprotocol/clientCapabilities": {}
    })
}

fn read_mcp_response<R: BufRead>(
    reader: &mut R,
    expected_id: i64,
) -> Result<serde_json::Value, String> {
    for _ in 0..MAX_MCP_LINES {
        let mut bytes = Vec::new();
        let n = reader
            .take((MAX_MCP_LINE_BYTES + 1) as u64)
            .read_until(b'\n', &mut bytes)
            .map_err(|err| format!("failed reading MCP response: {err}"))?;
        if n == 0 {
            return Err(format!("server exited before response id {expected_id}"));
        }
        if bytes.len() > MAX_MCP_LINE_BYTES {
            return Err("MCP response line exceeded 64 KiB".to_string());
        }
        let line = String::from_utf8_lossy(&bytes);
        let Ok(message) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
            continue;
        };
        let id = message.get("id").and_then(|value| value.as_i64());
        if id.is_none() {
            continue;
        }
        if id != Some(expected_id) {
            return Err(format!(
                "unexpected MCP response id {id:?}, expected {expected_id}"
            ));
        }
        if message.get("jsonrpc").and_then(|value| value.as_str()) != Some("2.0") {
            return Err("MCP response did not use JSON-RPC 2.0".to_string());
        }
        return Ok(message);
    }
    Err("MCP server emitted too many non-response lines".to_string())
}

fn reject_mcp_error(message: &serde_json::Value, id: i64) -> Result<(), String> {
    let Some(error) = message.get("error") else {
        return Ok(());
    };
    let code = error.get("code").and_then(serde_json::Value::as_i64);
    let detail = error
        .get("message")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("unknown JSON-RPC error");
    Err(format!(
        "MCP request id {id} returned JSON-RPC error {code:?}: {detail}"
    ))
}

fn validate_discover_result(message: &serde_json::Value) -> Result<(), String> {
    reject_mcp_error(message, 1)?;
    let result = message
        .get("result")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| "server/discover response did not contain a result object".to_string())?;
    if result.get("resultType").and_then(serde_json::Value::as_str) != Some("complete") {
        return Err("server/discover result is missing resultType=complete".to_string());
    }
    let versions = result
        .get("supportedVersions")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "server/discover result is missing supportedVersions".to_string())?;
    if !versions
        .iter()
        .any(|version| version.as_str() == Some(CURRENT_MCP_PROTOCOL))
    {
        return Err(format!(
            "server/discover does not support requested protocolVersion {CURRENT_MCP_PROTOCOL}"
        ));
    }
    if !result
        .get("capabilities")
        .and_then(serde_json::Value::as_object)
        .is_some_and(|capabilities| capabilities.get("tools").is_some_and(|v| v.is_object()))
    {
        return Err("server/discover result does not advertise tools capability".to_string());
    }
    Ok(())
}

fn is_legacy_discovery_response(message: &serde_json::Value) -> bool {
    if let Some(error) = message.get("error") {
        return error.get("code").and_then(serde_json::Value::as_i64) != Some(-32022);
    }
    message.pointer("/result/supportedVersions").is_none()
}

fn validate_initialize_result(message: &serde_json::Value) -> Result<String, String> {
    reject_mcp_error(message, 2)?;
    let result = message
        .get("result")
        .and_then(|value| value.as_object())
        .ok_or_else(|| "initialize response did not contain a result object".to_string())?;
    let negotiated = result
        .get("protocolVersion")
        .and_then(|value| value.as_str())
        .ok_or_else(|| "initialize result is missing protocolVersion".to_string())?;
    if !LEGACY_MCP_PROTOCOLS.contains(&negotiated) {
        return Err(format!(
            "initialize result protocolVersion is unsupported: {negotiated}"
        ));
    }
    if !result
        .get("capabilities")
        .is_some_and(serde_json::Value::is_object)
    {
        return Err("initialize result is missing capabilities".to_string());
    }
    if !result
        .get("serverInfo")
        .is_some_and(serde_json::Value::is_object)
    {
        return Err("initialize result is missing serverInfo".to_string());
    }
    Ok(negotiated.to_string())
}

fn append_environment_tags(notes: String) -> String {
    let mut tags = Vec::new();
    tags.push(format!("os:{}", env::consts::OS));
    if PathBuf::from("/.dockerenv").exists() || env::var_os("container").is_some() {
        tags.push("runtime:container".to_string());
    } else {
        tags.push("runtime:host".to_string());
    }
    if env::var_os("SSH_CONNECTION").is_some() || env::var_os("SSH_CLIENT").is_some() {
        tags.push("session:ssh".to_string());
    }
    if PathBuf::from("/etc/nv_tegra_release").exists() {
        tags.push("host:jetson".to_string());
    }

    if notes.trim().is_empty() {
        tags.join(" ")
    } else {
        format!("{} {}", notes.trim(), tags.join(" "))
    }
}

fn memorywhale_dir() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("MEMORYWHALE_DATA_DIR") {
        return Ok(PathBuf::from(path));
    }

    let base = dirs::data_local_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| "could not resolve local data directory".to_string())?;
    Ok(base.join("MemoryWhale"))
}

fn sessions_dir() -> Result<PathBuf, String> {
    Ok(memorywhale_dir()?.join("sessions"))
}

fn database_path() -> Result<PathBuf, String> {
    Ok(memorywhale_dir()?.join("memorywhale.sqlite3"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_version_reads_delphin_output() {
        assert_eq!(super::parse_version("delphin 0.4.0\n"), Some((0, 4, 0)));
        assert_eq!(super::parse_version("delphin v1.10.2"), Some((1, 10, 2)));
        assert_eq!(super::parse_version("usage: delphin"), None);
        assert!(super::parse_version("delphin 0.3.0").unwrap() < super::DELPHIN_MIN);
    }

    use super::*;
    use std::io::Cursor;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn powershell_string_is_ascii_and_keeps_every_character() {
        assert_eq!(
            powershell_string(r"C:\Users\ann\AppData\Local\MemoryWhale\memorywhale.ps1"),
            r#""C:\Users\ann\AppData\Local\MemoryWhale\memorywhale.ps1""#
        );
        assert_eq!(
            powershell_string(r"C:\Users\José\Müller 李\x.ps1"),
            r#""C:\Users\Jos$([char]0x00E9)\M$([char]0x00FC)ller $([char]0x674E)\x.ps1""#
        );
        assert_eq!(
            powershell_string("a$b`c\u{1F40B}"),
            r#""a`$b``c$([char]::ConvertFromUtf32(0x1F40B))""#
        );
    }

    static IMPORT_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn global_wires_sessions_on_unix_and_powershell_on_windows() {
        let expected = if cfg!(windows) {
            GlobalCapture::PowerShellHooks
        } else {
            GlobalCapture::Sessions
        };
        assert_eq!(global_capture(), expected);
    }

    #[test]
    fn global_powershell_targets_wire_pwsh_only_when_installed() {
        let home = std::env::temp_dir().join("mw-global-targets");
        for pwsh in [false, true] {
            let targets = powershell_targets_in(&home, pwsh);
            assert_eq!(targets.len(), 2);
            assert_eq!(targets[0].label, "Windows PowerShell 5.1");
            assert!(targets[0].installed, "Windows PowerShell is always wired");
            assert_eq!(targets[1].label, "PowerShell 7");
            assert_eq!(targets[1].installed, pwsh);
            for (target, windows_powershell) in targets.iter().zip([true, false]) {
                assert_eq!(
                    target.profile,
                    powershell_profile(&home, windows_powershell)
                );
            }
        }
        if cfg!(windows) {
            let targets = powershell_targets_in(&home, true);
            let folder = |t: &PowerShellTarget| {
                t.profile
                    .parent()
                    .and_then(Path::file_name)
                    .map(|name| name.to_string_lossy().into_owned())
            };
            assert_eq!(folder(&targets[0]).as_deref(), Some("WindowsPowerShell"));
            assert_eq!(folder(&targets[1]).as_deref(), Some("PowerShell"));
        }
    }

    #[test]
    fn take_ranking_consumes_only_the_option_value() {
        use memorywhale_core::Ranking;
        let v = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(
            take_ranking(&v(&["bayesian"])).unwrap(),
            (None, v(&["bayesian"]))
        );
        assert_eq!(
            take_ranking(&v(&["rust", "--ranking", "default"])).unwrap(),
            (Some(Ranking::Default), v(&["rust"]))
        );
        assert_eq!(
            take_ranking(&v(&["--ranking", "bayesian", "bayesian"])).unwrap(),
            (Some(Ranking::Bayesian), v(&["bayesian"]))
        );
        assert_eq!(
            take_ranking(&v(&["ranking:bayesian", "rust"])).unwrap(),
            (Some(Ranking::Bayesian), v(&["rust"]))
        );
        assert!(take_ranking(&v(&["rust", "--ranking"])).is_err());
        assert!(take_ranking(&v(&["rust", "--ranking", "--explain"])).is_err());
        assert!(take_ranking(&v(&["rust", "--ranking", "bayes"])).is_err());
        assert!(take_ranking(&v(&["ranking:"])).is_err());
    }

    #[test]
    fn mcp_probe_accepts_discovery_and_tools_list() {
        let output = concat!(
            "not-json\n",
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"resultType\":\"complete\",\"supportedVersions\":[\"2026-07-28\",\"2025-11-25\",\"2024-11-05\"],\"capabilities\":{\"tools\":{}}}}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"resultType\":\"complete\",\"tools\":[{\"name\":\"stats\"},{\"name\":\"remember\"}]}}\n"
        );
        let mut sent = Vec::new();
        let probe = run_mcp_probe(&mut sent, Cursor::new(output.as_bytes())).unwrap();
        assert_eq!(probe.protocol_version, CURRENT_MCP_PROTOCOL);
        assert_eq!(probe.tools, ["stats", "remember"]);
        let sent = String::from_utf8(sent).unwrap();
        assert!(sent.contains("server/discover"));
        assert!(!sent.contains("notifications/initialized"));
    }

    #[test]
    fn mcp_probe_negotiates_supported_legacy_protocols() {
        for protocol in LEGACY_MCP_PROTOCOLS {
            let output = format!(
                "{{\"jsonrpc\":\"2.0\",\"id\":1,\"error\":{{\"code\":-32601,\"message\":\"Method not found\"}}}}\n\
                 {{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{{\"protocolVersion\":\"{protocol}\",\"capabilities\":{{\"tools\":{{}}}},\"serverInfo\":{{\"name\":\"fixture\",\"version\":\"1\"}}}}}}\n\
                 {{\"jsonrpc\":\"2.0\",\"id\":3,\"result\":{{\"tools\":[{{\"name\":\"stats\"}}]}}}}\n"
            );
            let mut sent = Vec::new();
            let probe = run_mcp_probe(&mut sent, Cursor::new(output.as_bytes())).unwrap();
            assert_eq!(probe.protocol_version, protocol);
            assert_eq!(probe.tools, ["stats"]);
            let sent = String::from_utf8(sent).unwrap();
            assert!(sent.contains("initialize"));
            assert!(sent.contains(LEGACY_MCP_PROTOCOLS[0]));
            assert!(sent.contains("notifications/initialized"));
        }
    }

    #[test]
    fn mcp_probe_rejects_invalid_response_shape() {
        let output = "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{}}\n";
        let error = run_mcp_probe(&mut Vec::new(), Cursor::new(output.as_bytes())).unwrap_err();
        assert!(error.contains("protocolVersion"));
    }

    #[test]
    fn mcp_probe_rejects_incompatible_protocol_version() {
        let output = "{\"jsonrpc\":\"2.0\",\"id\":1,\"error\":{\"code\":-32022,\"message\":\"Unsupported protocol version\",\"data\":{\"supported\":[\"2099-01-01\"],\"requested\":\"2026-07-28\"}}}\n";
        let error = run_mcp_probe(&mut Vec::new(), Cursor::new(output.as_bytes())).unwrap_err();
        assert!(error.contains("Unsupported protocol version"));
    }

    #[test]
    fn mcp_probe_rejects_tools_before_discovery() {
        let output = concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[]}}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"resultType\":\"complete\",\"supportedVersions\":[\"2026-07-28\"],\"capabilities\":{\"tools\":{}}}}\n"
        );
        let error = run_mcp_probe(&mut Vec::new(), Cursor::new(output.as_bytes())).unwrap_err();
        assert!(error.contains("unexpected MCP response id"));
    }

    #[test]
    fn mcp_probe_reports_missing_binary() {
        let error = probe_mcp_server(
            "memorywhale-doctor-command-that-does-not-exist",
            &[],
            Duration::from_millis(100),
        )
        .unwrap_err();
        assert!(error.contains("unavailable"));
    }

    #[cfg(unix)]
    #[test]
    fn mcp_probe_terminates_a_hung_server() {
        let args = ["-c".to_string(), "exec sleep 5".to_string()];
        let started = std::time::Instant::now();
        let error = probe_mcp_server("sh", &args, Duration::from_millis(100)).unwrap_err();
        assert!(error.contains("timed out"));
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn exports_in_the_same_second_keep_separate_bundles() {
        let root = env::temp_dir().join(format!("mw-export-{}", getrandom::u64().unwrap()));
        fs::create_dir(&root).unwrap();
        let name = "project-app-20261229-010000";
        let first = create_export_bundle(&root, name).unwrap();
        assert_eq!(first, root.join(name));
        fs::create_dir(first.join("transcripts")).unwrap();
        let stale = first.join("transcripts/session-1.txt");
        fs::write(&stale, "previous export").unwrap();

        let second = create_export_bundle(&root, name).unwrap();
        assert_ne!(first, second);
        assert!(fs::read_dir(second).unwrap().next().is_none());
        assert_eq!(fs::read_to_string(stale).unwrap(), "previous export");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn import_redacts_split_secret_argv_and_survives_malformed_json() {
        let _env_guard = IMPORT_ENV_LOCK.lock().unwrap();
        let previous_data_dir = env::var_os("MEMORYWHALE_DATA_DIR");
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dest = env::temp_dir().join(format!("mw-import-argv-{unique}"));
        let src_dir = env::temp_dir().join(format!("mw-import-argv-src-{unique}"));
        fs::create_dir_all(&dest).unwrap();
        fs::create_dir_all(&src_dir).unwrap();
        env::set_var("MEMORYWHALE_DATA_DIR", &dest);

        // Panic-safe cleanup: restore the env and delete temp dirs even if an
        // assertion or unwrap fails mid-test.
        struct Cleanup {
            previous_data_dir: Option<std::ffi::OsString>,
            dest: std::path::PathBuf,
            src_dir: std::path::PathBuf,
        }
        impl Drop for Cleanup {
            fn drop(&mut self) {
                if let Some(value) = self.previous_data_dir.take() {
                    env::set_var("MEMORYWHALE_DATA_DIR", value);
                } else {
                    env::remove_var("MEMORYWHALE_DATA_DIR");
                }
                let _ = fs::remove_dir_all(&self.dest);
                let _ = fs::remove_dir_all(&self.src_dir);
            }
        }
        let _cleanup = Cleanup {
            previous_data_dir,
            dest: dest.clone(),
            src_dir: src_dir.clone(),
        };
        // A legacy-shaped source DB: minimal columns, a split-secret argv, and
        // one row with argv JSON no writer should have produced.
        let src_db = src_dir.join("memorywhale.sqlite3");
        let src_conn = Connection::open(&src_db).unwrap();
        src_conn
            .execute_batch(
                "CREATE TABLE command_runs (
                    id INTEGER PRIMARY KEY,
                    command TEXT NOT NULL,
                    argv_json TEXT NOT NULL,
                    cwd TEXT,
                    exit_code INTEGER,
                    stdout TEXT DEFAULT '',
                    stderr TEXT DEFAULT '',
                    notes TEXT DEFAULT '',
                    created_at TEXT NOT NULL);
                CREATE TABLE sessions (
                    id INTEGER PRIMARY KEY,
                    shell TEXT DEFAULT '',
                    cwd TEXT,
                    transcript_path TEXT DEFAULT '',
                    transcript TEXT DEFAULT '',
                    notes TEXT DEFAULT '',
                    started_at TEXT NOT NULL,
                    ended_at TEXT,
                    byte_count INTEGER DEFAULT 0,
                    status TEXT DEFAULT 'finished');
                INSERT INTO command_runs
                    (command, argv_json, cwd, exit_code, stdout, stderr, notes, created_at)
                VALUES ('deploy',
                        '[\"deploy\",\"--token\",\"supersecret99\"]',
                        '/tmp', 0, '', '', '', '2026-01-01T00:00:00Z');
                INSERT INTO command_runs
                    (command, argv_json, cwd, exit_code, stdout, stderr, notes, created_at)
                VALUES ('broken', '{not json', '/tmp', 1, '', '', '',
                        '2026-01-02T00:00:00Z');",
            )
            .unwrap();
        drop(src_conn);

        import_sqlite(&src_db).unwrap();

        let conn = Connection::open(dest.join("memorywhale.sqlite3")).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM command_runs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2, "malformed row must not abort the merge");
        let malformed_argv: String = conn
            .query_row(
                "SELECT argv_json FROM command_runs WHERE command = 'broken'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(malformed_argv, "[]", "fallback must store empty argv");
        let valid_argv: String = conn
            .query_row(
                "SELECT argv_json FROM command_runs WHERE command = 'deploy'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        // exact form: non-secret argv preserved, secret contextually redacted
        assert_eq!(valid_argv, r#"["deploy","--token","[REDACTED]"]"#);

        let all: String = conn
            .prepare("SELECT argv_json FROM command_runs ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .map(Result::unwrap)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!all.contains("supersecret99"), "raw secret imported");

        drop(conn);
        // env + temp dirs are restored by the Cleanup guard on drop
    }

    #[test]
    fn import_remaps_feedback_and_links_to_dest_ids() {
        use memorywhale_core::sqlite::{encode_id, Source};

        let _env_guard = IMPORT_ENV_LOCK.lock().unwrap();
        let previous_data_dir = env::var_os("MEMORYWHALE_DATA_DIR");
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dest = env::temp_dir().join(format!("mw-import-remap-{unique}"));
        let src_dir = env::temp_dir().join(format!("mw-import-remap-src-{unique}"));
        fs::create_dir_all(&dest).unwrap();
        fs::create_dir_all(&src_dir).unwrap();
        env::set_var("MEMORYWHALE_DATA_DIR", &dest);

        struct Cleanup {
            previous_data_dir: Option<std::ffi::OsString>,
            dest: std::path::PathBuf,
            src_dir: std::path::PathBuf,
        }
        impl Drop for Cleanup {
            fn drop(&mut self) {
                if let Some(value) = self.previous_data_dir.take() {
                    env::set_var("MEMORYWHALE_DATA_DIR", value);
                } else {
                    env::remove_var("MEMORYWHALE_DATA_DIR");
                }
                let _ = fs::remove_dir_all(&self.dest);
                let _ = fs::remove_dir_all(&self.src_dir);
            }
        }
        let _cleanup = Cleanup {
            previous_data_dir,
            dest: dest.clone(),
            src_dir: src_dir.clone(),
        };

        // Source row ids (7, 5) deliberately differ from the ids the fresh dest
        // will assign (1, 1), so a passing assertion proves the remap happened
        // rather than a coincidental id match.
        let src_db = src_dir.join("memorywhale.sqlite3");
        let src_conn = Connection::open(&src_db).unwrap();
        src_conn
            .execute_batch(
                "CREATE TABLE command_runs (
                    id INTEGER PRIMARY KEY, command TEXT NOT NULL, argv_json TEXT NOT NULL,
                    cwd TEXT, exit_code INTEGER, stdout TEXT DEFAULT '', stderr TEXT DEFAULT '',
                    notes TEXT DEFAULT '', created_at TEXT NOT NULL);
                CREATE TABLE bookmarks (
                    id INTEGER PRIMARY KEY, label TEXT NOT NULL, cwd TEXT, created_at TEXT NOT NULL);
                CREATE TABLE retrieval_feedback (
                    id INTEGER PRIMARY KEY, memory_id INTEGER NOT NULL, kind TEXT NOT NULL,
                    created_at TEXT NOT NULL, source_session_id INTEGER, actor TEXT, undone_at TEXT);
                CREATE TABLE memory_links (
                    from_id INTEGER NOT NULL, to_id INTEGER NOT NULL,
                    relation TEXT NOT NULL DEFAULT 'related', created_at TEXT,
                    PRIMARY KEY (from_id, to_id, relation));
                INSERT INTO command_runs (id, command, argv_json, cwd, exit_code, created_at)
                    VALUES (7, 'cargo build', '[\"cargo\",\"build\"]', '/tmp', 0, '2026-01-01T00:00:00Z');
                INSERT INTO bookmarks (id, label, created_at)
                    VALUES (5, 'the fix', '2026-01-02T00:00:00Z');
                INSERT INTO retrieval_feedback (memory_id, kind, created_at, actor)
                    VALUES (1000000007, 'helpful', '2026-01-03T00:00:00Z', 'agent');
                INSERT INTO retrieval_feedback (memory_id, kind, created_at, actor)
                    VALUES (3000000005, 'helpful', '2026-01-03T00:00:01Z', NULL);
                INSERT INTO retrieval_feedback (memory_id, kind, created_at, actor)
                    VALUES (1000000999, 'helpful', '2026-01-03T00:00:02Z', 'agent');
                INSERT INTO memory_links (from_id, to_id, relation, created_at)
                    VALUES (1000000007, 3000000005, 'related', '2026-01-04T00:00:00Z');
                INSERT INTO memory_links (from_id, to_id, relation, created_at)
                    VALUES (1000000007, 1000000999, 'related', '2026-01-04T00:00:01Z');",
            )
            .unwrap();
        drop(src_conn);

        import_sqlite(&src_db).unwrap();

        let conn = Connection::open(dest.join("memorywhale.sqlite3")).unwrap();
        let cmd_id: i64 = conn
            .query_row(
                "SELECT id FROM command_runs WHERE command = 'cargo build'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let note_id: i64 = conn
            .query_row(
                "SELECT id FROM bookmarks WHERE label = 'the fix'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let want_cmd = encode_id(Source::Command, cmd_id);
        let want_note = encode_id(Source::Note, note_id);

        // Both resolvable feedback rows landed pointing at the remapped memories;
        // the row whose target (command 999) never imported was skipped.
        let fb_ids: Vec<i64> = conn
            .prepare("SELECT memory_id FROM retrieval_feedback ORDER BY memory_id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        let mut want_fb = vec![want_cmd, want_note];
        want_fb.sort();
        assert_eq!(
            fb_ids, want_fb,
            "feedback must remap to dest ids and skip absent target"
        );

        // Only the link whose endpoints both imported lands, remapped.
        let links: Vec<(i64, i64, String)> = conn
            .prepare("SELECT from_id, to_id, relation FROM memory_links")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(links, vec![(want_cmd, want_note, "related".to_string())]);

        drop(conn);

        // Re-import must be idempotent: same counts, no duplicates.
        import_sqlite(&src_db).unwrap();
        let conn = Connection::open(dest.join("memorywhale.sqlite3")).unwrap();
        let fb_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM retrieval_feedback", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fb_count, 2, "re-import must not duplicate feedback");
        let link_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM memory_links", [], |r| r.get(0))
            .unwrap();
        assert_eq!(link_count, 1, "re-import must not duplicate links");
        drop(conn);
    }

    #[test]
    fn feedback_rejects_orphans_bad_args_and_noop_undo() {
        let conn = Connection::open_in_memory().unwrap();
        memorywhale_cli::storage::initialize(&conn).unwrap();
        conn.execute(
            "INSERT INTO command_runs (command, argv_json, created_at)
             VALUES ('cargo build', '[]', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        let mem = memory_map(&conn).unwrap().into_keys().next().unwrap();
        let run = |a: &[&str]| {
            let args: Vec<String> = a.iter().map(|s| s.to_string()).collect();
            feedback_on(&conn, &args)
        };
        let m = mem.to_string();

        assert!(run(&["add", "999999999", "helpful"]).is_err(), "orphan id");
        assert!(
            run(&["add", &m, "helpful", "--actor"]).is_err(),
            "dangling --actor"
        );
        assert!(
            run(&["add", &m, "helpful", "extra"]).is_err(),
            "unknown arg"
        );
        assert!(run(&["add", &m, "helpful", "--bogus", "x"]).is_err());
        run(&["add", &m, "helpful", "--actor", "codex"]).unwrap();
        let actor: String = conn
            .query_row("SELECT actor FROM retrieval_feedback", [], |r| r.get(0))
            .unwrap();
        assert_eq!(actor, "codex");

        assert!(run(&["undo", "777"]).is_err(), "nonexistent undo");
        assert!(
            run(&["undo", "1", "--actor", "x"]).is_err(),
            "extra undo args"
        );
        assert!(run(&["show"]).is_err(), "show needs an id");
        assert!(run(&["show", "999"]).is_err(), "missing feedback");
        assert!(run(&["show", "1", "extra"]).is_err(), "extra show args");
        run(&["undo", "1"]).unwrap();
        assert!(run(&["undo", "1"]).is_err(), "repeated undo");
    }

    #[test]
    fn import_validates_agent_provenance_and_fills_legacy_duplicate() {
        let _env_guard = IMPORT_ENV_LOCK.lock().unwrap();
        let previous_data_dir = env::var_os("MEMORYWHALE_DATA_DIR");
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dest = env::temp_dir().join(format!("mw-import-agent-{unique}"));
        let src_dir = env::temp_dir().join(format!("mw-import-agent-src-{unique}"));
        fs::create_dir_all(&dest).unwrap();
        fs::create_dir_all(&src_dir).unwrap();
        env::set_var("MEMORYWHALE_DATA_DIR", &dest);

        struct Cleanup {
            previous_data_dir: Option<std::ffi::OsString>,
            dest: std::path::PathBuf,
            src_dir: std::path::PathBuf,
        }
        impl Drop for Cleanup {
            fn drop(&mut self) {
                if let Some(value) = self.previous_data_dir.take() {
                    env::set_var("MEMORYWHALE_DATA_DIR", value);
                } else {
                    env::remove_var("MEMORYWHALE_DATA_DIR");
                }
                let _ = fs::remove_dir_all(&self.dest);
                let _ = fs::remove_dir_all(&self.src_dir);
            }
        }
        let _cleanup = Cleanup {
            previous_data_dir,
            dest: dest.clone(),
            src_dir: src_dir.clone(),
        };

        let dest_conn = open_session_db().unwrap();
        dest_conn
            .execute(
                "INSERT INTO command_runs
                 (command, argv_json, created_at, agent)
                 VALUES ('duplicate', '[\"duplicate\"]', '2026-01-01T00:00:00Z', NULL)",
                [],
            )
            .unwrap();
        drop(dest_conn);

        let src_db = src_dir.join("memorywhale.sqlite3");
        let src_conn = Connection::open(&src_db).unwrap();
        src_conn
            .execute_batch(
                "CREATE TABLE command_runs (
                    id INTEGER PRIMARY KEY,
                    command TEXT NOT NULL,
                    argv_json TEXT NOT NULL,
                    cwd TEXT,
                    exit_code INTEGER,
                    stdout TEXT DEFAULT '',
                    stderr TEXT DEFAULT '',
                    notes TEXT DEFAULT '',
                    created_at TEXT NOT NULL,
                    agent TEXT
                );
                INSERT INTO command_runs
                    (command, argv_json, created_at, agent)
                VALUES
                    ('claude-run', '[\"claude-run\"]', '2026-01-02T00:00:00Z', 'claude'),
                    ('rho-run', '[\"rho-run\"]', '2026-01-03T00:00:00Z', 'rho'),
                    ('forged-run', '[\"forged-run\"]', '2026-01-04T00:00:00Z', 'not-a-supported-agent'),
                    ('secret-run', '[\"secret-run\"]', '2026-01-05T00:00:00Z', 'sk-live-secret'),
                    ('duplicate', '[\"duplicate\"]', '2026-01-01T00:00:00Z', 'rho');",
            )
            .unwrap();
        drop(src_conn);

        import_sqlite(&src_db).unwrap();

        let conn = Connection::open(dest.join("memorywhale.sqlite3")).unwrap();
        let mut stmt = conn
            .prepare("SELECT command, agent FROM command_runs ORDER BY command")
            .unwrap();
        let rows: Vec<(String, Option<String>)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(
            rows,
            vec![
                ("claude-run".to_string(), Some("claude".to_string())),
                ("duplicate".to_string(), Some("rho".to_string())),
                ("forged-run".to_string(), None),
                ("rho-run".to_string(), Some("rho".to_string())),
                ("secret-run".to_string(), None),
            ]
        );
    }

    #[test]
    fn compare_rejects_invalid_ids() {
        let args = vec!["abc".to_string(), "2".to_string()];
        assert_eq!(
            compare_command_runs(&args).unwrap_err(),
            "invalid run id: abc"
        );
    }

    #[test]
    fn prune_skips_case_linked_runs_and_cascades_unlinked_arguments() {
        let conn = Connection::open_in_memory().unwrap();
        memorywhale_cli::storage::initialize(&conn).unwrap();
        for id in [1_i64, 2] {
            conn.execute("INSERT INTO command_runs(id,command,argv_json,created_at) VALUES(?1,'old','[]','2000-01-01T00:00:00Z')", params![id]).unwrap();
            conn.execute(
                "INSERT INTO command_arguments(command_run_id,position,value) VALUES(?1,0,'arg')",
                params![id],
            )
            .unwrap();
        }
        memorywhale_cli::case_files::create(
            &conn,
            &["--title", "keep", "--command-ids", "2"].map(String::from),
        )
        .unwrap();
        assert_eq!(
            prune_command_runs(&conn, "2020-01-01T00:00:00Z").unwrap(),
            1
        );
        let remaining: Vec<i64> = conn
            .prepare("SELECT command_run_id FROM command_arguments")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(remaining, vec![2]);
        let runs: i64 = conn
            .query_row("SELECT COUNT(*) FROM command_runs", [], |r| r.get(0))
            .unwrap();
        assert_eq!(runs, 1);
    }

    #[test]
    fn prune_keeps_case_runs_and_recipes_but_drops_recipe_source_links() {
        let conn = Connection::open_in_memory().unwrap();
        memorywhale_cli::storage::initialize(&conn).unwrap();
        for id in [1_i64, 2] {
            conn.execute("INSERT INTO command_runs(id,command,argv_json,created_at) VALUES(?1,'old','[]','2000-01-01T00:00:00Z')", params![id]).unwrap();
        }
        memorywhale_cli::case_files::create(
            &conn,
            &["--title", "keep", "--command-ids", "2"].map(String::from),
        )
        .unwrap();
        conn.execute_batch(
            "INSERT INTO command_recipes(id,description,args_json,expected_criteria,created_at)
                 VALUES(7,'r','[]','','2026-01-01T00:00:00Z');
             INSERT INTO command_recipe_sources(recipe_id,command_run_id,position) VALUES(7,1,0);",
        )
        .unwrap();
        let tx = conn.unchecked_transaction().unwrap();
        assert_eq!(prune_command_runs(&tx, "2020-01-01T00:00:00Z").unwrap(), 1);
        tx.commit().unwrap();
        let count = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(
            count("SELECT id FROM command_runs"),
            2,
            "case-linked run kept"
        );
        assert_eq!(
            count("SELECT COUNT(*) FROM command_recipes"),
            1,
            "recipe kept"
        );
        assert_eq!(count("SELECT COUNT(*) FROM command_recipe_sources"), 0);
    }

    #[test]
    fn context_args_reject_negative_limit() {
        let args = vec!["--limit".to_string(), "-1".to_string()];
        let err = parse_context_args(&args).unwrap_err();
        assert!(err.contains("--limit"), "{err}");
        assert!(err.contains("non-negative"), "{err}");
    }

    #[test]
    fn context_args_accept_positive_and_zero_limit_and_default() {
        let positive = vec!["--limit".to_string(), "1".to_string()];
        assert_eq!(parse_context_args(&positive).unwrap(), (None, false, 1));
        let zero = vec!["--limit".to_string(), "0".to_string()];
        assert_eq!(parse_context_args(&zero).unwrap(), (None, false, 0));
        let default: Vec<String> = Vec::new();
        assert_eq!(parse_context_args(&default).unwrap(), (None, false, 8));
    }

    #[test]
    fn context_args_reject_missing_limit_value() {
        let args = vec!["--limit".to_string()];
        let err = parse_context_args(&args).unwrap_err();
        assert!(err.contains("--limit requires a number"), "{err}");
    }

    #[test]
    fn compare_text_removes_terminal_controls_after_redaction_and_truncates() {
        let value = "token=secret\x1b]8;;https://evil.test\x07visible\x1b[2J";
        let rendered = compare_text(value);
        assert!(!rendered.contains('\x1b'));
        assert!(!rendered.contains("secret"));
        assert!(rendered.contains("visible"));
        assert_eq!(compare_text(&"x".repeat(20_001)).len(), 20_000);
    }
}
