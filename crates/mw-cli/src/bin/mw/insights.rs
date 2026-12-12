//! Local activity and review commands. Never invoke an agent.
use chrono::{Local, Utc};
use memorywhale_core::sqlite::{encode_id, Source};
use rusqlite::Connection;
use std::collections::{BTreeMap, HashSet};
use std::io::{IsTerminal, Write};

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
        if std::io::stdout().is_terminal() {
            // Never interpret terminal control codes from captured output.
            let mut safe = String::new();
            for c in text.chars() {
                if c.is_control() && !matches!(c, '\n' | '\t') {
                    safe.extend(c.escape_default());
                } else {
                    safe.push(c);
                }
            }
            println!("{safe}");
            return Ok(());
        }
        return std::io::stdout()
            .write_all(text.as_bytes())
            .map_err(|e| e.to_string());
    }
    if args.len() != 1 {
        return Err(format!("usage: mw {cmd}"));
    }
    if cmd == "onboard" {
        memorywhale_cli::integrate::onboard();
        return Ok(());
    }
    let mut conn = super::open_session_db()?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    if cmd == "recap" {
        recap(&tx).map_err(|e| e.to_string())
    } else {
        health(&tx)
    }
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

fn counts(items: &BTreeMap<String, usize>) -> String {
    let mut entries: Vec<_> = items.iter().collect();
    entries.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    entries
        .into_iter()
        .map(|(name, n)| format!("{name} ×{n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn recap(conn: &Connection) -> rusqlite::Result<()> {
    let today = Local::now().date_naive().to_string();
    let mut stmt = conn.prepare(
        "SELECT cwd, 'session', NULL, NULL, NULL, NULL FROM sessions WHERE date(started_at,'localtime')=?1
         UNION ALL SELECT cwd, 'turn', NULL, NULL, NULL, NULL FROM agent_turns WHERE date(ts,'localtime')=?1
         UNION ALL SELECT cwd, 'run', agent, exit_code, command, CAST(json_extract(CASE WHEN json_valid(argv_json) THEN argv_json END,'$[1]') AS TEXT) FROM command_runs WHERE date(created_at,'localtime')=?1")?;
    let mut rows = stmt.query([&today])?;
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
                let mut words = command.split_whitespace();
                let program = words
                    .next()
                    .unwrap_or("")
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or("");
                // Summarize common tasks without printing arbitrary shell arguments.
                let arg: Option<String> = row.get(5)?;
                let task = match (program, words.next().or(arg.as_deref())) {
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
    println!("Daily recap · {today} · local time");
    if groups.is_empty() {
        println!("No activity recorded today.");
    }
    for (cwd, a) in groups {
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

fn health(conn: &Connection) -> Result<(), String> {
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
    groups.retain(|_, ids| ids.len() > 1);
    println!(
        "\nDuplicate groups · {} (ignoring extra whitespace)",
        groups.len()
    );
    for (label, ids) in groups.iter().take(10) {
        println!("  {ids:?}  {}", snippet(label));
    }

    let mut reviewed = HashSet::new();
    let mut conflicts = Vec::new();
    let mut stmt = conn.prepare("SELECT id,left_memory_id,right_memory_id,status FROM contradiction_flags ORDER BY id DESC").map_err(|e|e.to_string())?;
    let mut rows = stmt.query([]).map_err(|e| e.to_string())?;
    while let Some(row) = rows.next().map_err(|e| e.to_string())? {
        let (id, a, b, status): (i64, i64, i64, String) =
            row.try_into().map_err(|e: rusqlite::Error| e.to_string())?;
        reviewed.insert((a, b));
        if matches!(status.as_str(), "pending" | "confirmed") {
            conflicts.push(format!("#{a} ↔ #{b}  {status} flag {id}"));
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
                conflicts.push(format!("#{a} ↔ #{b}  possible · mw contradictions {a} {b}"));
            }
        }
    }
    println!(
        "\nConflict candidates · {} (stored flags and scan of newest {} notes)",
        conflicts.len(),
        recent.len()
    );
    for pair in conflicts.iter().take(10) {
        println!("  {pair}");
    }
    println!("\nUp to 10 per section. Inspect with mw explain <id> or mw contradictions list. No decisions applied.");
    Ok(())
}
