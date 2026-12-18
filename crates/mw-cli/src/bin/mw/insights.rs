//! Local activity and review commands. Never invoke an agent.
use chrono::{Local, Utc};
use memorywhale_core::sqlite::{encode_id, Source};
use rusqlite::Connection;
use std::collections::{BTreeMap, HashSet};

pub(super) fn run(args: &[String]) -> Result<(), String> {
    let cmd = args[0].as_str();
    if cmd == "preview" {
        if args.len() > 3 {
            return Err("usage: mw preview [tool [JSON]]".into());
        }
        let tool = args.get(1).map(String::as_str).unwrap_or("get_context");
        let params = serde_json::from_str(args.get(2).map(String::as_str).unwrap_or("{}"))
            .map_err(|e| format!("invalid tool arguments: {e}"))?;
        let text = memorywhale_cli::mcp::preview(tool, &params)?;
        eprintln!("Local preview of {tool} · may contain private data · nothing sent");
        return super::print_preview(&text);
    }
    if cmd == "recap" {
        let mut format = RecapFormat::Text;
        let mut flag = None;
        for arg in &args[1..] {
            match arg.as_str() {
                "--json" if format == RecapFormat::Text => format = RecapFormat::Json,
                "--markdown" if format == RecapFormat::Text => format = RecapFormat::Markdown,
                date @ ("--yesterday" | "--week") if flag.is_none() => flag = Some(date),
                _ => {
                    return Err(
                        "usage: mw recap [--json | --markdown] [--yesterday | --week]".into(),
                    )
                }
            }
        }
        let mut conn = super::open_session_db()?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        return recap(&tx, flag, format).map_err(|e| e.to_string());
    }
    let flag = args.get(1).map(String::as_str);
    match (cmd, flag) {
        ("health", None | Some("--json")) if args.len() <= 2 => {}
        ("onboard", None) => {
            memorywhale_cli::integrate::onboard();
            return Ok(());
        }
        ("onboard", Some("--json")) if args.len() <= 2 => {
            println!("{}", memorywhale_cli::integrate::onboard_json());
            return Ok(());
        }
        ("health", _) => return Err("usage: mw health [--json]".into()),
        _ => return Err("usage: mw onboard [--json]".into()),
    }
    let mut conn = super::open_session_db()?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    health(&tx, flag.is_some())
}

#[derive(Default)]
struct Activity {
    sessions: usize,
    turns: usize,
    commands: usize,
    failed: usize,
    agents: BTreeMap<String, usize>,
    tools: BTreeMap<String, usize>,
}

/// Returns the bare program name from a command word, so `C:\tools\git.exe`
/// and `npm.cmd` match the same names as `git` and `npm`. Only Windows
/// executable suffixes are stripped and case-folded; Unix names are untouched.
fn program_name(word: &str) -> String {
    let base = word.rsplit(['/', '\\']).next().unwrap_or("");
    let lower = base.to_ascii_lowercase();
    for ext in [".exe", ".cmd", ".bat"] {
        if let Some(stem) = lower.strip_suffix(ext) {
            return stem.to_string();
        }
    }
    base.to_string()
}

fn counts(items: &BTreeMap<String, usize>) -> String {
    let mut entries: Vec<_> = items.iter().collect();
    entries.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    entries
        .into_iter()
        .map(|(name, n)| format!("{name} ×{n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(PartialEq)]
enum RecapFormat {
    Text,
    Json,
    Markdown,
}

// Keep untrusted labels on one line and outside Markdown links, HTML and emphasis.
fn markdown_label(label: &str) -> String {
    let mut text = String::new();
    for c in label.chars() {
        if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') {
            text.extend(c.escape_debug());
        } else {
            if r"\`*_{}[]()<>#+!|~&$".contains(c) {
                text.push('\\');
            }
            text.push(c);
        }
    }
    text
}

fn recap(conn: &Connection, flag: Option<&str>, format: RecapFormat) -> rusqlite::Result<()> {
    let today = Local::now().date_naive();
    let (start, end) = match flag {
        Some("--week") => (today - chrono::Days::new(6), today),
        Some("--yesterday") => {
            let day = today - chrono::Days::new(1);
            (day, day)
        }
        _ => (today, today),
    };
    let mut stmt = conn.prepare(
        "SELECT cwd, 'session', NULL, NULL, NULL, NULL, NULL FROM sessions WHERE date(started_at,'localtime') BETWEEN ?1 AND ?2
         UNION ALL SELECT cwd, 'turn', NULL, NULL, NULL, NULL, NULL FROM agent_turns WHERE date(ts,'localtime') BETWEEN ?1 AND ?2
         UNION ALL SELECT cwd, 'run', agent, exit_code, command,
             CAST(json_extract(CASE WHEN json_valid(argv_json) THEN argv_json END,'$[1]') AS TEXT),
             command IS json_extract(CASE WHEN json_valid(argv_json) THEN argv_json END,'$[0]')
         FROM command_runs WHERE date(created_at,'localtime') BETWEEN ?1 AND ?2")?;
    let mut rows = stmt.query([start.to_string(), end.to_string()])?;
    let mut groups = BTreeMap::<String, Activity>::new();
    while let Some(row) = rows.next()? {
        let cwd = row
            .get::<_, Option<String>>(0)?
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "(no folder)".into());
        let group = groups.entry(cwd).or_default();
        match row.get::<_, String>(1)?.as_str() {
            "session" => group.sessions += 1,
            "turn" => group.turns += 1,
            _ => {
                group.commands += 1;
                if row.get::<_, Option<i64>>(3)?.is_some_and(|code| code != 0) {
                    group.failed += 1;
                }
                let agent = row
                    .get::<_, Option<String>>(2)?
                    .unwrap_or_else(|| "terminal/unknown".into());
                *group.agents.entry(agent).or_default() += 1;
                let command: String = row.get(4)?;
                let arg: Option<String> = row.get(5)?;
                let is_executable: bool = row.get(6)?;
                // mw-run stores the entire executable path as argv[0]. Shell hooks
                // can instead store a command line with a quoted executable.
                let (exe, subcommand) = if is_executable && arg.is_some() {
                    (command.as_str(), arg.as_deref())
                } else {
                    let line = command.trim_start();
                    let (exe, rest) = line
                        .strip_prefix('"')
                        .and_then(|quoted| quoted.split_once('"'))
                        .or_else(|| line.split_once(char::is_whitespace))
                        .unwrap_or((line, ""));
                    (exe, rest.split_whitespace().next().or(arg.as_deref()))
                };
                let program = program_name(exe);
                // Summarize common tasks without printing arbitrary shell arguments.
                let task = match (program.as_str(), subcommand) {
                    ("git", Some("commit")) => "commit attempts",
                    ("git", _) => "version control",
                    ("cargo" | "npm" | "pnpm" | "yarn" | "go", Some("test")) | ("pytest", _) => {
                        "tests"
                    }
                    ("cargo" | "npm" | "pnpm" | "yarn" | "go", Some("build")) | ("make", _) => {
                        "builds"
                    }
                    ("cargo" | "npm" | "pnpm" | "yarn" | "go", _) => "development",
                    _ => "other",
                };
                *group.tools.entry(task.into()).or_default() += 1;
            }
        }
    }
    if format == RecapFormat::Json {
        // Counts only: no command arguments, output or conversation text.
        let folders: Vec<_> = groups
            .iter()
            .map(|(cwd, a)| {
                serde_json::json!({
                    "folder": cwd,
                    "sessions": a.sessions,
                    "turns": a.turns,
                    "commands": a.commands,
                    "failures": a.failed,
                    "sources": a.agents,
                    "tasks": a.tools,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "start": start.to_string(),
                "end": end.to_string(),
                "timezone": "local",
                "folders": folders,
            })
        );
        return Ok(());
    }
    let markdown = format == RecapFormat::Markdown;
    let heading = if markdown { "# " } else { "" };
    if start == end {
        println!("{heading}Daily recap · {start} · local time");
    } else {
        println!("{heading}Weekly recap · {start} through {end} · local time");
    }
    if groups.is_empty() {
        println!("No activity recorded for this period.");
    }
    for (cwd, a) in groups {
        if markdown {
            println!("\n## {}\n", markdown_label(&cwd));
            println!(
                "- Sessions started {} · Agent turns {} · Commands {} · Failed {}",
                a.sessions, a.turns, a.commands, a.failed
            );
            if a.commands > 0 {
                println!("- Sources: {}", markdown_label(&counts(&a.agents)));
                println!("- Tasks: {}", counts(&a.tools));
            }
            continue;
        }
        println!(
            "\n{}\n  Sessions started {} · Agent turns {} · Commands {} · Failed {}",
            cwd.escape_debug(),
            a.sessions,
            a.turns,
            a.commands,
            a.failed
        );
        if a.commands > 0 {
            println!(
                "  Sources  {}\n  Tasks    {}",
                counts(&a.agents).escape_debug(),
                counts(&a.tools)
            );
        }
    }
    Ok(())
}

// Avoid loading terminal output and transcripts to inspect saved lessons.
fn active_notes(conn: &Connection) -> rusqlite::Result<Vec<memorywhale_core::Memory>> {
    let mut stmt = conn.prepare(
        "SELECT id,label,created_at FROM bookmarks
         WHERE approved=1 AND status='active' AND trim(label) <> ''",
    )?;
    let rows = stmt.query_map([], |row| {
        let timestamp: String = row.get(2)?;
        let created_at = chrono::DateTime::parse_from_rfc3339(&timestamp)
            .map(|d| d.to_utc())
            .unwrap_or(chrono::DateTime::UNIX_EPOCH);
        Ok(memorywhale_core::Memory {
            id: encode_id(Source::Note, row.get(0)?),
            text: row.get(1)?,
            created_at,
            last_used: created_at,
            mentions: 1,
            importance: 0.8,
            tags: vec!["note".into()],
            embedding: None,
            agent: None,
        })
    })?;
    rows.collect()
}

fn snippet(text: &str) -> String {
    super::compare_text(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(84)
        .collect()
}

#[derive(serde::Serialize)]
struct Conflict {
    left_id: i64,
    right_id: i64,
    status: String,
    flag_id: Option<i64>,
}

fn health(conn: &Connection, json: bool) -> Result<(), String> {
    let mut notes = active_notes(conn).map_err(|e| e.to_string())?;
    notes.sort_by_key(|m| std::cmp::Reverse((m.created_at, m.id)));
    let cutoff = Utc::now() - chrono::Duration::days(90);
    let mut groups = BTreeMap::<String, Vec<i64>>::new();
    let mut old = Vec::new();
    for note in &notes {
        let key = note.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if !key.is_empty() {
            groups.entry(key).or_default().push(note.id);
        }
        if note.created_at < cutoff {
            old.push(note);
        }
    }
    groups.retain(|_, ids| ids.len() > 1);
    let mut reviewed = HashSet::new();
    let mut conflicts = Vec::new();
    let mut stmt = conn.prepare("SELECT id,left_memory_id,right_memory_id,status FROM contradiction_flags ORDER BY id DESC").map_err(|e|e.to_string())?;
    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let (id, a, b, status): (i64, i64, i64, String) =
            row.try_into().map_err(|e: rusqlite::Error| e.to_string())?;
        reviewed.insert((a, b));
        if matches!(status.as_str(), "pending" | "confirmed") {
            conflicts.push(Conflict {
                left_id: a,
                right_id: b,
                status,
                flag_id: Some(id),
            });
        }
    }
    // Bound the quadratic heuristic and never reopen a rejected pair.
    let recent = &notes[..notes.len().min(100)];
    for (i, left) in recent.iter().enumerate() {
        for right in &recent[..i] {
            let (a, b) = (left.id.min(right.id), left.id.max(right.id));
            if !reviewed.contains(&(a, b))
                && memorywhale_core::contradiction::inspect(left, right).is_some()
            {
                conflicts.push(Conflict {
                    left_id: a,
                    right_id: b,
                    status: "possible".into(),
                    flag_id: None,
                });
            }
        }
    }
    if json {
        println!(
            "{}",
            serde_json::json!({
                "active_notes": notes.len(),
                "stale_after_days": 90,
                "potentially_stale_ids": old.iter().map(|n|n.id).collect::<Vec<_>>(),
                "duplicate_groups": groups.values().collect::<Vec<_>>(),
                "scanned_notes": recent.len(),
                "conflicts": conflicts
            })
        );
        return Ok(());
    }
    println!("Memory health · {} active approved notes", notes.len());
    println!("\nPotentially stale · {} older than 90 days", old.len());
    for note in old.iter().rev().take(10) {
        println!(
            "  #{}  {}  {}",
            note.id,
            note.created_at.date_naive(),
            snippet(&note.text)
        );
    }

    println!(
        "\nDuplicate groups · {} (ignoring extra whitespace)",
        groups.len()
    );
    for (label, ids) in groups.iter().take(10) {
        println!("  {ids:?}  {}", snippet(label));
    }

    println!(
        "\nConflict candidates · {} (stored flags and scan of newest {} notes)",
        conflicts.len(),
        recent.len()
    );
    for pair in conflicts.iter().take(10) {
        let (a, b) = (pair.left_id, pair.right_id);
        if let Some(id) = pair.flag_id {
            println!("  #{a} ↔ #{b}  {} flag {id}", pair.status);
        } else {
            println!("  #{a} ↔ #{b}  possible · mw contradictions {a} {b}");
        }
    }
    println!("\nUp to 10 per section. Inspect with mw explain <id> or mw contradictions list. No decisions applied.");
    Ok(())
}
