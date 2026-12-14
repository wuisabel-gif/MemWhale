//! Bounded, read-only project views shared by MCP prompts, tools and CLI preview.
use rusqlite::{Connection, OptionalExtension};
use std::collections::HashSet;

pub(super) fn scope(raw: &str) -> Result<&str, String> {
    let name = raw.trim().strip_prefix("project:").unwrap_or(raw.trim());
    if name.is_empty()
        || name.len() > 256
        || name.chars().any(char::is_control)
        || (!std::path::Path::new(name).is_absolute()
            && !name
                .chars()
                .all(|c| c.is_alphanumeric() || ".-_".contains(c)))
    {
        return Err("provide an exact project tag or absolute working directory".into());
    }
    Ok(name)
}

fn excerpt(text: &str) -> String {
    let mut chars = text
        .trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c });
    let mut out: String = chars.by_ref().take(240).collect();
    if chars.next().is_some() {
        out.push('…');
    }
    out
}

pub(super) fn report(raw: &str, failure: Option<(&str, Option<&str>)>) -> Result<String, String> {
    let project = scope(raw)?;
    let path = crate::database_path()?;
    let empty = if failure.is_some() {
        "No matching fixes in this project."
    } else {
        "No recorded handoff for this project."
    };
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(empty.into());
    }
    let conn = crate::storage::open_read_only(&path)?;
    let result =
        read(&conn, project, failure).map_err(|e| format!("project lookup failed: {e}"))?;
    Ok(if result.is_empty() {
        empty.into()
    } else {
        result
    })
}

fn read(
    conn: &Connection,
    project: &str,
    failure: Option<(&str, Option<&str>)>,
) -> rusqlite::Result<String> {
    let sections = notes(conn, project, failure.map(|(line, _)| line))?;
    if let Some((line, command)) = failure {
        let [_, _, fixes] = sections;
        return retries(conn, project, line, command, fixes);
    }
    let mut output = ["Decisions", "Recorded TODOs", "Lessons"]
        .into_iter()
        .zip(sections)
        .filter(|(_, items)| !items.is_empty())
        .map(|(title, items)| format!("{title}\n{}", items.join("\n")))
        .collect::<Vec<_>>()
        .join("\n\n");
    // The Rho observer cannot display a response. On resume, consult only
    // the latest event in this directory. A success or missing evidence ends it.
    if std::path::Path::new(project).is_absolute() {
        if let Some(hint) = latest_hint(conn, project)? {
            if !output.is_empty() {
                output.push_str("\n\n");
            }
            output.push_str(&hint);
        }
    }
    Ok(output)
}

fn notes(
    conn: &Connection,
    project: &str,
    error: Option<&str>,
) -> rusqlite::Result<[Vec<String>; 3]> {
    let mut sections = [Vec::new(), Vec::new(), Vec::new()];
    let mut seen = HashSet::new();
    let tag = format!("project:{project} ");
    let mut stmt = conn.prepare(
        "SELECT id,created_at,label FROM bookmarks
        WHERE approved=1 AND status='active'
          AND (expires_at IS NULL OR julianday(expires_at) > julianday('now'))
          AND (cwd=?1 OR instr(label,?2)=1)
        ORDER BY created_at DESC,id DESC",
    )?;
    let mut rows = stmt.query([project, &tag])?;
    while let Some(row) = rows.next()? {
        let label: String = row.get(2)?;
        let text = if let Some(t) = label.strip_prefix(&tag) {
            t.trim()
        } else if label.starts_with("project:") {
            continue;
        } else {
            label.trim()
        };
        if text.is_empty() {
            continue;
        }
        let kind = if let Some(line) = error {
            let lower = text.to_lowercase();
            if !lower.contains("fix:") || !lower.contains(&line.to_lowercase()) {
                continue;
            }
            2
        } else if text.starts_with("decision:") {
            0
        } else if text.starts_with("todo:") {
            1
        } else {
            2
        };
        let item = excerpt(text);
        if sections[kind].len() < 3 && seen.insert(item.clone()) {
            sections[kind].push(format!(
                "- note #{} · {} · {item}",
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?
            ));
        }
        if sections.iter().all(|s| s.len() == 3) || (error.is_some() && sections[2].len() == 3) {
            break;
        }
    }
    Ok(sections)
}

fn latest_hint(conn: &Connection, cwd: &str) -> rusqlite::Result<Option<String>> {
    let event = conn
        .query_row(
            "SELECT id,created_at,command,stderr,exit_code,notes FROM command_runs
         WHERE agent='rho' AND cwd=?1 ORDER BY id DESC LIMIT 1",
            [cwd],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, String>(5)?,
                ))
            },
        )
        .optional()?;
    let Some((id, date, cmd, err, exit, metadata)) = event else {
        return Ok(None);
    };
    if exit.is_none_or(|code| code == 0)
        || cmd.is_empty()
        || cmd == "[rho:after_tool_use]"
        || metadata.contains("rho:truncated")
        || crate::project_of(&metadata).is_some()
    {
        return Ok(None);
    }
    let Some(line) = crate::salient_error_line(&err) else {
        return Ok(None);
    };
    let [_, _, fixes] = notes(conn, cwd, Some(line))?;
    let matches = retries(conn, cwd, line, Some(&cmd), fixes)?;
    Ok((!matches.is_empty())
        .then(|| format!("Prior evidence for Rho run #{id} · {date}\n{matches}")))
}

fn retries(
    conn: &Connection,
    project: &str,
    line: &str,
    command: Option<&str>,
    mut fixes: Vec<String>,
) -> rusqlite::Result<String> {
    let mut seen = HashSet::new();

    if fixes.len() < 3 {
        // A passing retry is evidence of recovery, never proof of a particular fix.
        let mut stmt = conn.prepare(
            "SELECT id,created_at,command,exit_code,instr(stderr,?2),cwd,notes
                FROM command_runs WHERE (cwd=?1 OR instr(notes,'project:' || ?1)>0)
                AND (?3 IS NULL OR command=?3) AND exit_code IS NOT NULL
                ORDER BY id DESC LIMIT 2000",
        )?;
        let mut rows = stmt.query(rusqlite::params![project, line, command])?;
        let mut passed = std::collections::HashMap::new();
        while let Some(row) = rows.next()? {
            let notes: String = row.get(6)?;
            let cwd: Option<String> = row.get(5)?;
            if let Some(tag) = crate::project_of(&notes) {
                if tag != project {
                    continue;
                }
            } else if cwd.as_deref() != Some(project) {
                continue;
            }
            let cmd: String = row.get(2)?;
            if cmd.is_empty() || cmd == "[rho:after_tool_use]" {
                continue;
            }
            let id: i64 = row.get(0)?;
            let key = (cmd.clone(), cwd);
            if row.get::<_, i64>(3)? == 0 {
                passed.insert(key, id);
            } else if row.get::<_, i64>(4)? > 0 {
                if let Some(retry) = passed.get(&key).filter(|_| seen.insert(cmd.clone())) {
                    fixes.push(format!(
                        "- run #{id} · {} · {} passed later (run #{retry}); cause unknown",
                        row.get::<_, String>(1)?,
                        excerpt(&cmd)
                    ));
                    if fixes.len() == 3 {
                        break;
                    }
                }
            }
        }
    }
    Ok(fixes.join("\n"))
}
