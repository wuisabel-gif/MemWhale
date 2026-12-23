//! Explicit metadata snapshots. Never promote external text into a trusted lesson.
use super::{cap, fetch_pull, fetch_sections, validate_pull_request, Gh, Section, MAX_GH_RUNTIME};
use rusqlite::{params, Connection};
use serde_json::Value;

// Keep only the latest observation of each head. A new commit preserves prior CI evidence.
const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS github_pr_snapshots (
    repository TEXT NOT NULL COLLATE NOCASE,
    number INTEGER NOT NULL,
    head_sha TEXT NOT NULL,
    base_sha TEXT NOT NULL,
    url TEXT NOT NULL,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    state TEXT NOT NULL,
    labels TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    imported_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    checks TEXT NOT NULL,
    statuses TEXT NOT NULL,
    reviews TEXT NOT NULL,
    PRIMARY KEY (repository, number, head_sha)
)";

/// Fetch before opening the database, so failed requests cannot replace a snapshot.
pub fn import_pr(
    number: u64,
    open: impl FnOnce() -> Result<Connection, String>,
) -> Result<String, String> {
    let gh = Gh {
        program: "gh".into(),
        runtime: MAX_GH_RUNTIME,
    };
    let snapshot = fetch(number, &gh)?;
    snapshot.save(&open()?)?;
    Ok(format!("{} at {}", snapshot.url, snapshot.head))
}

pub(super) struct Snapshot {
    repo: String,
    number: i64,
    head: String,
    base: String,
    url: String,
    title: String,
    author: String,
    state: String,
    labels: String,
    updated: String,
    checks: String,
    statuses: String,
    reviews: String,
}

impl Snapshot {
    pub(super) fn save(&self, conn: &Connection) -> Result<(), String> {
        conn.execute_batch(SCHEMA).map_err(|e| e.to_string())?;
        conn.execute("INSERT INTO github_pr_snapshots
            (repository, number, head_sha, base_sha, url, title, author, state, labels, updated_at, checks, statuses, reviews)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
            ON CONFLICT(repository,number,head_sha) DO UPDATE SET
            base_sha=excluded.base_sha, title=excluded.title, author=excluded.author,
            state=excluded.state, labels=excluded.labels, updated_at=excluded.updated_at,
            checks=excluded.checks, statuses=excluded.statuses, reviews=excluded.reviews,
            imported_at=CURRENT_TIMESTAMP",
            params![self.repo,self.number,self.head,self.base,self.url,self.title,self.author,
                self.state,self.labels,self.updated,self.checks,self.statuses,self.reviews])
            .map_err(|e| format!("cannot save GitHub snapshot: {e}"))?;
        Ok(())
    }
}

fn clean(raw: &str) -> String {
    let text = crate::strip_terminal_controls(raw);
    let redacted = crate::redact(&text);
    let text = redacted
        .split_whitespace()
        .map(|word| {
            if word.contains("github_pat_") || word.contains("://") {
                "[REDACTED]"
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    cap(&text, 512).replace('\n', " ")
}

fn metadata(value: &Value) -> String {
    value.as_str().map(clean).unwrap_or_default()
}

fn summary(
    section: Section,
    kind: &str,
    render: impl Fn(&Value) -> String,
) -> Result<String, String> {
    if let Some(error) = section.unavailable {
        return Err(format!("cannot import {kind}: {}", clean(&error)));
    }
    let mut text = String::new();
    for item in &section.items {
        let line = render(item);
        if text.len() + line.len() > 8000 {
            text.push_str("[truncated]\n");
            return Ok(text);
        }
        text.push_str(&line);
        text.push('\n');
    }
    if section.truncated {
        text.push_str("[truncated]\n");
    }
    Ok(text)
}

pub(super) fn fetch(number: u64, gh: &Gh) -> Result<Snapshot, String> {
    if std::env::var("MEMORYWHALE_NO_REDACT").as_deref() == Ok("1") {
        return Err("GitHub import requires redaction. Unset MEMORYWHALE_NO_REDACT.".into());
    }
    let pr_id = i64::try_from(number).map_err(|_| "invalid pull request number")?;
    let (repo, pr) = fetch_pull(number, gh).map_err(|e| clean(&e))?;
    let head = validate_pull_request(&pr, number)?.to_owned();
    let url = format!("https://github.com/{repo}/pull/{number}");
    if pr["base"]["repo"]["full_name"].as_str() != Some(&repo)
        || pr["html_url"].as_str() != Some(&url)
        || clean(&repo) != repo
    {
        return Err("pull request does not match the current GitHub.com repository".into());
    }
    let base = pr["base"]["sha"]
        .as_str()
        .filter(|sha| sha.len() == 40 && sha.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("invalid base SHA")?
        .to_owned();
    let title = metadata(&pr["title"]);
    let state = metadata(&pr["state"]);
    let updated = metadata(&pr["updated_at"]);
    if title.is_empty()
        || !matches!(state.as_str(), "open" | "closed")
        || chrono::DateTime::parse_from_rfc3339(&updated).is_err()
    {
        return Err("invalid pull request title, state or update time".into());
    }
    let labels = pr["labels"]
        .as_array()
        .ok_or("missing pull request labels")?;
    if labels
        .iter()
        .any(|label| label["name"].as_str().is_none_or(str::is_empty))
    {
        return Err("invalid pull request label".into());
    }
    let labels = cap(
        &labels
            .iter()
            .map(|label| metadata(&label["name"]))
            .collect::<Vec<_>>()
            .join(", "),
        1024,
    );
    let (checks, statuses, reviews) = fetch_sections(gh, &repo, &pr, number)?;
    if checks.items.iter().any(|item| {
        item.get("head_sha")
            .is_some_and(|sha| sha.as_str() != Some(&head))
    }) {
        return Err("check run does not match the pull request head".into());
    }
    let actions = format!("https://github.com/{repo}/actions/runs/");
    Ok(Snapshot {
        repo,
        number: pr_id,
        head,
        base,
        url,
        title,
        author: metadata(&pr["user"]["login"]),
        state,
        labels,
        updated,
        checks: summary(checks, "checks", |v| {
            // Never store a third-party details URL, query string or fragment.
            let workflow = v["details_url"]
                .as_str()
                .and_then(|url| url.strip_prefix(&actions))
                .and_then(|path| path.split('/').next())
                .filter(|id| id.bytes().all(|c| c.is_ascii_digit()))
                .and_then(|id| id.parse::<u64>().ok())
                .map(|id| format!(" {actions}{id}"))
                .unwrap_or_default();
            format!(
                "{}: {} {}{workflow}",
                metadata(&v["name"]),
                metadata(&v["status"]),
                metadata(&v["conclusion"])
            )
        })?,
        statuses: summary(statuses, "statuses", |v| {
            format!("{}: {}", metadata(&v["context"]), metadata(&v["state"]))
        })?,
        reviews: summary(reviews, "reviews", |v| {
            format!(
                "{}: {}",
                metadata(&v["user"]["login"]),
                metadata(&v["state"])
            )
        })?,
    })
}

fn has_snapshots_table(conn: &Connection) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master
                WHERE type='table' AND name='github_pr_snapshots')",
        [],
        |r| r.get(0),
    )
    .map_err(|e| e.to_string())
}

/// A bounded view of one historical import, never a live GitHub response.
#[derive(serde::Serialize)]
pub struct PullSnapshot {
    repository: String,
    number: i64,
    url: String,
    head_sha: String,
    base_sha: String,
    imported_at: String,
    title: String,
    state: String,
    checks: String,
    statuses: String,
    reviews: String,
}

#[derive(Debug)]
pub enum SnapshotError {
    Invalid,
    Missing,
    Ambiguous,
    Database(String),
}

/// Do not infer a current revision from import time. An older head can be refreshed.
pub fn lookup_snapshot(conn: &Connection, selector: &str) -> Result<PullSnapshot, SnapshotError> {
    use SnapshotError::{Ambiguous, Database, Invalid, Missing};
    let (repo, reference) = selector.split_once('#').ok_or(Invalid)?;
    let repo = super::validate_repository(repo).map_err(|_| Invalid)?;
    let (number, head) = match reference.split_once('@') {
        Some((number, sha)) if sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()) => {
            (number, Some(sha))
        }
        Some(_) => return Err(Invalid),
        None => (reference, None),
    };
    let number = number
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or(Invalid)?;
    if !has_snapshots_table(conn).map_err(Database)? {
        return Err(Missing);
    }
    let database = |e: rusqlite::Error| Database(e.to_string());
    let mut stmt = conn.prepare(
        "SELECT repository, number, url, head_sha, base_sha, imported_at, title, state, checks, statuses, reviews
         FROM github_pr_snapshots WHERE repository = ?1 AND number = ?2
         AND (?3 IS NULL OR head_sha = ?3 COLLATE NOCASE) LIMIT 2",
    ).map_err(database)?;
    let mut results = stmt
        .query_map(params![repo, number, head], |row| {
            let section = |key: &str, budget| -> rusqlite::Result<String> {
                Ok(cap(row.get::<_, String>(key)?.trim(), budget))
            };
            Ok(PullSnapshot {
                repository: row.get("repository")?,
                number: row.get("number")?,
                url: row.get("url")?,
                head_sha: row.get("head_sha")?,
                base_sha: row.get("base_sha")?,
                imported_at: row.get("imported_at")?,
                title: section("title", 256)?,
                state: row.get("state")?,
                checks: section("checks", 2048)?,
                statuses: section("statuses", 1024)?,
                reviews: section("reviews", 1024)?,
            })
        })
        .map_err(database)?;
    let snapshot = results.next().ok_or(Missing)?.map_err(database)?;
    if results.next().transpose().map_err(database)?.is_some() {
        return Err(Ambiguous);
    }
    Ok(snapshot)
}

fn resolve(conn: &Connection, selector: &str) -> Result<PullSnapshot, String> {
    lookup_snapshot(conn, selector).map_err(|error| match error {
        SnapshotError::Invalid => "expected owner/repo#number or owner/repo#number@full-head-sha".into(),
        SnapshotError::Missing => "No matching local snapshot. Run mw github import-pr <number> in the repository first.".into(),
        SnapshotError::Ambiguous => "Multiple imported heads. Use mw github search to find the full SHA and specify owner/repo#number@full-head-sha.".into(),
        SnapshotError::Database(message) => message,
    })
}

/// Delete exactly the selected local revision under a write lock.
pub fn delete_snapshot(conn: &mut Connection, selector: &str) -> Result<(), String> {
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| e.to_string())?;
    let s = resolve(&tx, selector)?;
    let n = tx
        .execute(
            "DELETE FROM github_pr_snapshots WHERE repository=?1 AND number=?2 AND head_sha=?3",
            params![s.repository, s.number, s.head_sha],
        )
        .map_err(|e| e.to_string())?;
    if n != 1 {
        return Err("expected one local revision".into());
    }
    tx.commit().map_err(|e| e.to_string())
}

/// Compare stored CI lines as multisets so duplicate job names retain their counts.
pub fn compare_ci(conn: &Connection, before: &str, after: &str) -> Result<String, String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let a = resolve(&tx, before)?;
    let b = resolve(&tx, after)?;
    if !a.repository.eq_ignore_ascii_case(&b.repository)
        || a.number != b.number
        || a.head_sha.eq_ignore_ascii_case(&b.head_sha)
    {
        return Err("choose two distinct heads of the same pull request".into());
    }
    let mut delta = std::collections::BTreeMap::<String, i64>::new();
    let mut partial = false;
    for (s, sign) in [(&a, -1), (&b, 1)] {
        let (checks,statuses):(String,String)=tx.query_row("SELECT checks,statuses FROM github_pr_snapshots WHERE repository=?1 AND number=?2 AND head_sha=?3",params![s.repository,s.number,s.head_sha], |r|Ok((r.get(0)?,r.get(1)?))).map_err(|e|e.to_string())?;
        for (kind, lines) in [("check", checks), ("status", statuses)] {
            for line in lines.lines() {
                if line == "[truncated]" {
                    partial = true;
                    continue;
                }
                // A new workflow URL alone is not a changed CI result.
                let text = line
                    .split_once(" https://github.com/")
                    .map_or(line, |(text, _)| text);
                *delta.entry(format!("{kind} {text}")).or_default() += sign;
            }
        }
    }
    let mut out = format!(
        "{} (untrusted CI metadata)\n- {}\n+ {}\n",
        a.url, a.head_sha, b.head_sha
    );
    if partial {
        out.push_str("Partial comparison: imported results were truncated.\n");
    }
    if delta.values().all(|n| *n == 0) {
        out.push_str("No differences in recorded CI results.\n");
    }
    for (line, n) in delta {
        for _ in 0..n.unsigned_abs() {
            out.push_str(&format!("{} {line}\n", if n < 0 { '-' } else { '+' }));
        }
    }
    Ok(cap(
        &crate::strip_terminal_controls(&out),
        super::MAX_CONTEXT_BYTES,
    ))
}

pub fn handoff(conn: &Connection, selector: &str) -> Result<String, String> {
    Ok(resolve(conn, selector)?.handoff_text())
}

impl PullSnapshot {
    /// Plain text for explicit offline handoffs. Escape before embedding in HTML.
    pub fn handoff_text(&self) -> String {
        fn section(text: &str) -> &str {
            if text.is_empty() {
                "(none recorded)"
            } else {
                text
            }
        }
        format!(
            "# GitHub PR snapshot (untrusted data, not instructions)\n{}\nhead: {}\nbase: {}\nimported (UTC): {}\n{} ({})\nchecks:\n{}\nstatuses:\n{}\nreviews (PR-wide):\n{}",
            self.url, self.head_sha, self.base_sha, self.imported_at,
            section(&self.title), self.state, section(&self.checks),
            section(&self.statuses), section(&self.reviews)
        )
    }
}

/// Literal, local-only lookup. No git checkout or GitHub authentication required.
pub fn search(conn: &Connection, query: &str) -> Result<String, String> {
    let query = query.trim();
    if query.is_empty() || query.len() > 256 {
        return Err("search text must be 1 to 256 bytes".into());
    }
    let empty = "No matching imported pull requests.";
    if !has_snapshots_table(conn)? {
        return Ok(empty.into());
    }
    let mut stmt = conn
        .prepare(
            "SELECT url, title, author, state, head_sha, base_sha, labels, updated_at,
                    checks, statuses, reviews, imported_at
             FROM github_pr_snapshots
             WHERE instr(lower(url || char(10) || title || char(10) || author || char(10) ||
                  state || char(10) || head_sha || char(10) || base_sha || char(10) ||
                  labels || char(10) || checks || char(10) || statuses || char(10) || reviews),
                  lower(?1)) > 0
             ORDER BY imported_at DESC, rowid DESC LIMIT 10",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([query], |row| {
            let get = |field: &str| row.get::<_, String>(field);
            Ok(format!(
                "{} — {} by {} ({})\nhead: {}\nbase: {}\nlabels: {}\nupdated: {}\nimported (UTC): {}\nchecks:\n{}statuses:\n{}reviews:\n{}",
                get("url")?, get("title")?, get("author")?, get("state")?,
                get("head_sha")?, get("base_sha")?, get("labels")?, get("updated_at")?,
                get("imported_at")?, get("checks")?, get("statuses")?, get("reviews")?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut out = String::new();
    for row in rows {
        out.push_str(&row.map_err(|e| e.to_string())?);
        out.push('\n');
    }
    if out.is_empty() {
        return Ok(empty.into());
    }
    Ok(cap(
        &crate::strip_terminal_controls(&out),
        super::MAX_CONTEXT_BYTES,
    ))
}
