//! MCP tool implementations shared by stdio and HTTP transports.

use chrono::Utc;
use memorywhale_core::engine::MemoryEngine;
use rusqlite::{params, Connection};
use serde_json::{json, Value};

/// Default `recent_errors` page size, matching `mw context`.
const RECENT_ERRORS_DEFAULT_LIMIT: i64 = 8;
/// Upper bound so a remote MCP client cannot ask SQLite for every failed run.
/// Named in the tool schema and in the error when the asked value is outside it.
const RECENT_ERRORS_MAX_LIMIT: i64 = 64;

pub(super) const TOOL_NAMES: [&str; 6] = [
    "recent_errors",
    "search_memory",
    "get_context",
    "remember",
    "similar_failures",
    "stats",
];

/// What the transport knows about the client making a call.
#[derive(Clone, Copy, Default)]
pub(super) struct Caller<'a> {
    /// The client's name, used to attribute what it writes.
    pub name: Option<&'a str>,
    /// The directory a stdio server was started in. `None` over HTTP, where
    /// the server's directory is not the client's.
    pub dir: Option<&'a str>,
    /// `mw preview`: a person looking at what an agent would be given. A
    /// preview writes nothing.
    pub preview: bool,
}

pub(super) fn is_known_tool(name: &str) -> bool {
    TOOL_NAMES.contains(&name)
}

pub(super) fn tool_defs() -> Value {
    json!([
        {
            "name": "recent_errors",
            "description": "Recent failed commands (non-zero exit) with their error output. Use this first when debugging a recurring failure.",
            "inputSchema": {"type": "object", "properties": {
                "project_path": {"type": "string", "description": "absolute workspace directory within the active root; required over HTTP"},
                "limit": {"type": "integer", "description": "max results (default 8, max 64)"}
            }}
        },
        {
            "name": "search_memory",
            "description": "Search remembered commands, sessions, and notes for a term. Results are ranked by an explainable engine and each includes the reasons it ranked where it did.",
            "inputSchema": {"type": "object", "properties": {
                "query": {"type": "string", "description": "text to search for"},
                "view": {"type":"string", "enum":["sidebar"], "description":"Return a JSON page for an explicit project_path. An empty query browses ranked memories."},
                "page": {"type":"integer","minimum":0,"maximum":9,"description":"Zero-based sidebar page of ten hits (default 0)"},
                "project": {"type": "string", "description": "optional: only memory recorded for this project, e.g. demo"},
                "project_path": {"type": "string", "description": "optional absolute path to an existing workspace directory; combined with project and Roots defaults; required for HTTP; must stay within the active root"},
                "machine": {"type": "string", "description": "optional: only memory recorded on this machine"},
                "agent": {"type": "string", "enum": crate::SEARCH_AGENTS, "description": "optional producing agent; terminal matches NULL/manual records"},
                "explain": {"type": "boolean", "description": "optional: include full per-signal ranking details and snippet/provenance status"},
                "mode": {"type": "string", "enum": ["evidence", "lessons", "recipes", "failures"], "description": "optional conservative retrieval view: evidence = everything except saved notes (commands, sessions, documents, conversations); lessons = all saved notes (remember and mark share storage); recipes = notes with a fix: marker; failures = error-tagged memories"},
                "ranking": {"type": "string", "enum": ["default", "bayesian"], "description": "optional opt-in evidence_score/posterior_proxy ranking; not a calibrated probability"},
                "use_feedback": {"type": "boolean", "description": "optional opt-in: reorder results by recorded retrieval feedback (helpful boosts, irrelevant/outdated/contradicted demote; only active feedback, order only, relevance scores unchanged)"}
            }, "required": ["query"]}
        },
        {
            "name": "get_context",
            "description": "The most relevant remembered memory, engine-ranked, optionally scoped to a project or machine. Each result includes the reasons it was ranked where it did. With view \"playbook\", returns instead the lessons saved for the repository you are working in, as a short block to read before starting a task.",
            "inputSchema": {"type": "object", "properties": {
                "handoff":{"type":"boolean","description":"Read only active approved project notes grouped by decision, todo and lesson. Requires project; omit machine and agent."},
                "project": {"type": "string", "description": "project tag, e.g. project:demo"},
                "project_path": {"type": "string", "description": "optional absolute path to an existing workspace directory; combined with project and Roots defaults; required for HTTP; must stay within the active root"},
                "machine": {"type": "string", "description": "optional: only memory recorded on this machine"},
                "agent": {"type": "string", "enum": crate::SEARCH_AGENTS, "description": "optional producing agent; terminal matches NULL/manual records"},
                "view": {"type": "string", "enum": ["playbook", "github_pr"], "description": "playbook returns saved lessons for cwd. github_pr reads one untrusted, previously imported PR snapshot for the active GitHub origin over stdio. Pass only pr and optional head_sha."},
                "pr": {"type": "integer", "minimum": 1, "description": "required with view github_pr: imported pull request number"},
                "head_sha": {"type": "string", "pattern": "^[0-9a-fA-F]{40}$", "description": "with view github_pr: full head SHA, required for multiple imported revisions"},
                "cwd": {"type": "string", "description": "with view playbook: absolute directory inside the workspace. Defaults to the active project or, without a workspace, the stdio launch directory"}
            }}
        },
        {
            "name": "remember",
            "description": "Save a freeform lesson or conclusion for later — e.g. 'the E0308 in camera-driver was the fps field being a string; fix: parse it as i32'. Use this once you've figured out *why* something failed or *how* a fix worked, so future sessions (yours or a teammate's) don't have to re-derive it. Findable later via search_memory and get_context.",
            "inputSchema": {"type": "object", "properties": {
                "text": {"type": "string", "description": "the lesson or conclusion to remember"},
                "project_path": {"type": "string", "description": "optional absolute path to an existing workspace directory stored as the note cwd; required for HTTP; must stay within the active root"},
                "cwd": {"type": "string", "description": "optional absolute path within project_path; over stdio it defaults to the directory the server was started in"}
            }, "required": ["text"]}
        },
        {
            "name": "similar_failures",
            "description": "Check whether an error you just hit has occurred before, and whether a later run resolved it. Pass the error output (and the command that produced it, if you have it) and get an evidence-only history — how many times this exact failure was seen and how often a later run of the same command succeeded — plus a pointer to a concrete past occurrence to go look at. Pass `command` for an exact fingerprint match; without it we fall back to a best-effort text match.",
            "inputSchema": {"type": "object", "properties": {
                "project":{"type":"string","description":"Exact project tag or absolute working directory. Returns up to three matching fix notes or successful retries."},
                "error_text": {"type": "string", "description": "the error/stderr output you hit"},
                "command": {"type": "string", "description": "optional: the command that produced it, e.g. cargo build — enables an exact fingerprint match"}
            }, "required": ["error_text"]}
        },
        {
            "name": "stats",
            "description": "Health/liveness check for the memory store: confirm it's reachable and populated, and report the machine, workspace, and database scope before relying on the other tools. Returns memory/error counts, the most-recent timestamp, db path, machine and machine_source, hostname, workspace/workspace_source/workspace_error, scope, and recall counters.",
            "inputSchema": {"type": "object", "properties": {}}
        }
    ])
}

fn open() -> Result<Connection, String> {
    crate::storage::open()
}

pub(super) fn call_tool(name: &str, args: &Value, caller: Caller<'_>) -> Result<String, String> {
    call_tool_scoped(name, args, caller, &super::scope::ScopeContext::no_roots())
}

pub(super) fn call_tool_scoped(
    name: &str,
    args: &Value,
    caller: Caller<'_>,
    scope_context: &super::scope::ScopeContext,
) -> Result<String, String> {
    let client_name = caller.name;
    // Resolve once, before dispatch, so special views cannot bypass a Roots change.
    // Stats must remain available to diagnose a missing workspace.
    if name == "stats" {
        return stats(scope_context);
    }
    let project_path = resolved_project_path(args, scope_context)?;
    if project_path.is_some()
        && (name == "similar_failures"
            || (name == "get_context" && args.get("handoff") == Some(&Value::Bool(true))))
    {
        return Err("similar_failures and project handoff cannot be limited to a workspace; use search_memory instead".into());
    }
    if name == "get_context" {
        if args.get("view").and_then(Value::as_str) == Some("github_pr") {
            return github_view(args, caller, project_path.as_deref());
        }
        if args.get("pr").is_some() || args.get("head_sha").is_some() {
            return Err("pr and head_sha require view github_pr".into());
        }
    }
    match name {
        "recent_errors" => {
            let limit = recent_errors_limit(args)?;
            recent_errors(limit, project_path.as_deref())
        }
        "search_memory" => search_memory(args, project_path.as_deref(), None),
        "get_context" => match args.get("view") {
            None | Some(Value::Null) => {
                let project = args.get("project").and_then(Value::as_str);
                if let Some(flag) = args.get("handoff") {
                    if flag.as_bool().ok_or("handoff must be boolean")? {
                        if args.get("machine").is_some() || args.get("agent").is_some() {
                            return Err("handoff supports project scope only".into());
                        }
                        return super::project::report(
                            project.ok_or("handoff requires project")?,
                            None,
                        );
                    }
                }
                get_context(
                    project,
                    project_path.as_deref(),
                    scope_arg(args, "machine"),
                    agent_arg(args)?,
                )
            }
            Some(Value::String(view)) if view == "playbook" => {
                if args.get("handoff").is_some() {
                    return Err("playbook takes no 'handoff'".into());
                }
                playbook_view(args, caller, project_path.as_deref())
            }
            Some(_) => Err(
                "get_context's 'view' must be \"playbook\" or \"github_pr\" when given".to_string(),
            ),
        },
        "remember" => {
            let text = args
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| "remember needs a 'text'".to_string())?;
            let explicit_cwd = args.get("cwd").is_some_and(|value| !value.is_null());
            let cwd = directory("remember", args, caller)?;
            let mut cwd = cwd
                .map(std::path::PathBuf::from)
                .map(|path| super::scope::normalize_absolute_path(&path))
                .transpose()?;
            if let Some(root) = project_path.as_deref() {
                if let Some(candidate) = cwd.as_deref() {
                    if !super::scope::path_is_within(root, candidate) {
                        if explicit_cwd {
                            return Err("remember's cwd must be within project_path".to_string());
                        }
                        cwd = None;
                    }
                }
            }
            let cwd = cwd.as_deref().or(project_path.as_deref());
            remember_tool(text, cwd, client_name)
        }
        "similar_failures" => {
            let error_text = args
                .get("error_text")
                .and_then(Value::as_str)
                .ok_or_else(|| "similar_failures needs an 'error_text'".to_string())?;
            if let Some(project) = args.get("project") {
                let line = crate::salient_error_line(error_text).ok_or("missing error line")?;
                return super::project::report(
                    project.as_str().ok_or("project must be a string")?,
                    Some((line, scope_arg(args, "command"))),
                );
            }
            let conn = open()?;
            Ok(similar_failures_report(
                &conn,
                error_text,
                scope_arg(args, "command"),
            ))
        }
        other => Err(format!("unknown tool: {other}")),
    }
}

/// A snapshot belongs to a GitHub repository, not to a project tag. Never
/// let tool arguments supply a repository name or redirect the launch path.
fn github_view(
    args: &Value,
    caller: Caller<'_>,
    root: Option<&std::path::Path>,
) -> Result<String, String> {
    let launch = caller
        .dir
        .ok_or("github_pr requires local stdio or mw preview")?;
    if args.as_object().is_some_and(|args| {
        args.keys()
            .any(|key| !matches!(key.as_str(), "view" | "pr" | "head_sha"))
    }) {
        return Err("github_pr accepts only view, pr and optional head_sha".into());
    }
    let number = args
        .get("pr")
        .and_then(Value::as_i64)
        .filter(|n| *n > 0)
        .ok_or("github_pr requires a positive integer 'pr'")?;
    let head = match args.get("head_sha") {
        None => None,
        Some(Value::String(sha))
            if sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            Some(sha)
        }
        Some(_) => return Err("github_pr needs a full 40-character head_sha".into()),
    };
    let dir = match root {
        Some(path) => path.to_str().ok_or("workspace path is not UTF-8")?,
        None => launch,
    };
    let repo = crate::repository::discover(dir)
        .ok_or("github_pr requires a Git checkout with a GitHub.com origin")?;
    // General discovery skips unsupported gitdirs (including submodules).
    // A PR lookup must never fall back to a parent checkout across one.
    let start = std::fs::canonicalize(dir).map_err(|_| "cannot resolve workspace")?;
    let worktree = std::path::Path::new(&repo.worktree_root);
    if !start.starts_with(worktree) {
        return Err("cannot verify Git checkout".into());
    }
    for parent in start.ancestors().take_while(|path| *path != worktree) {
        match parent.join(".git").symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err("cannot verify nested Git checkout".into()),
        }
    }
    let name = repo
        .id
        .strip_prefix("remote:github.com/")
        .ok_or("github_pr requires a GitHub.com origin")?;
    let mut selector = format!("{name}#{number}");
    if let Some(sha) = head {
        selector.push('@');
        selector.push_str(sha);
    }
    let path = crate::database_path()?;
    if !path.is_file() {
        return Err("No local database. Run mw github import-pr <number> first.".into());
    }
    let conn = crate::storage::open_read_only(&path)?;
    crate::github::handoff(&conn, &selector)
}

fn recent_errors_limit(args: &Value) -> Result<i64, String> {
    let Some(limit) = args.get("limit") else {
        return Ok(RECENT_ERRORS_DEFAULT_LIMIT);
    };
    let Some(limit) = limit.as_i64() else {
        return Ok(RECENT_ERRORS_DEFAULT_LIMIT);
    };
    if !(1..=RECENT_ERRORS_MAX_LIMIT).contains(&limit) {
        return Err(format!(
            "recent_errors limit is {RECENT_ERRORS_MAX_LIMIT} (asked {limit})"
        ));
    }
    Ok(limit)
}

fn recent_errors(limit: i64, root: Option<&std::path::Path>) -> Result<String, String> {
    let conn = open()?;
    let has_command_runs: bool = conn
        .query_row(
            "SELECT EXISTS(
                 SELECT 1 FROM sqlite_master
                  WHERE type IN ('table', 'view') AND name COLLATE NOCASE = ?1
             )",
            ["command_runs"],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;
    // A brand-new store has only the bookmarks table; `command_runs` appears
    // once something is recorded. Treat only its absence as "no failures yet";
    // present-table preparation/query/row errors remain visible to MCP callers.
    if !has_command_runs {
        return Ok("(no failed commands recorded)".to_string());
    }
    let mut stmt = conn
        .prepare(
            "SELECT argv_json, cwd, exit_code, stderr, notes, created_at, agent
             FROM command_runs
             WHERE exit_code IS NOT NULL AND exit_code != 0
             ORDER BY id DESC LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;
    // Stream newest first. An out-of-scope row must not consume a result slot.
    let sql_limit = if root.is_some() { -1 } else { limit };
    let rows = stmt
        .query_map(params![sql_limit], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut out = String::new();
    let mut remaining = limit;
    for row in rows {
        let (argv_json, cwd, exit_code, stderr, notes, created_at, agent) =
            row.map_err(|e| e.to_string())?;
        if !memorywhale_core::provenance::is_valid(agent.as_deref()) {
            continue;
        }
        if let Some(root) = root {
            let Some(dir) = cwd.as_deref() else { continue };
            if !super::scope::path_is_within_normalized(root, std::path::Path::new(dir)) {
                continue;
            }
        }
        let argv: Vec<String> = serde_json::from_str(&argv_json).unwrap_or_default();
        out.push_str(&format!(
            "- `{}` (exit {}, {}, agent: {})\n  cwd: {}\n  err: {}\n  note: {}\n",
            argv.join(" "),
            exit_code.unwrap_or(-1),
            created_at,
            memorywhale_core::provenance::label(agent.as_deref()),
            cwd.unwrap_or_default(),
            last_line(&stderr, 240),
            notes.trim()
        ));
        remaining -= 1;
        if remaining == 0 {
            break;
        }
    }
    Ok(if out.is_empty() {
        "(no failed commands recorded)".to_string()
    } else {
        out
    })
}

fn hit_snippet(text: &str) -> String {
    text.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim()
        .chars()
        .take(160)
        .collect()
}

const PAGE_SIZE: usize = 10;
const PAGE_COUNT: usize = 10;

fn sidebar_page(args: &Value) -> Result<Option<usize>, String> {
    match args.get("view") {
        None if args.get("page").is_none() => return Ok(None),
        Some(view) if view == "sidebar" => {}
        _ => {
            return Err(
                "search_memory supports only view 'sidebar' and page requires that view".into(),
            )
        }
    }
    // resolved_project_path has already validated the path against Roots.
    if args.get("project_path").is_none() {
        return Err("sidebar requires an explicit project_path".into());
    }
    match args.get("page") {
        None => Ok(Some(0)),
        Some(value) => value
            .as_u64()
            .filter(|&page| page < PAGE_COUNT as u64)
            .map(|page| Some(page as usize))
            .ok_or_else(|| "sidebar page must be an integer from 0 to 9".into()),
    }
}

fn render_sidebar(hits: &[memorywhale_core::ScoredMemory], page: usize) -> String {
    let start = page * PAGE_SIZE;
    let items: Vec<_> = hits
        .iter()
        .skip(start)
        .take(PAGE_SIZE)
        .map(|sm| {
            let (source, id) = memorywhale_core::sqlite::decode_id(sm.memory.id);
            json!({
                "id": format!("{}:{id}", source.tag()),
                "source": source.tag(),
                "date": sm.memory.created_at.to_rfc3339(),
                "snippet": hit_snippet(&sm.memory.text),
                "detail": {
                    "agent": memorywhale_core::provenance::label(sm.memory.agent.as_deref()),
                    "reasons": sm.reasons()
                }
            })
        })
        .collect();
    json!({"page":page,"items":items,"has_more":hits.len() > start + PAGE_SIZE}).to_string()
}

/// One ranked hit rendered for an agent: score, source, a snippet, the
/// `reasons` the engine ranked it where it did, and — for remembered notes —
/// who wrote it, so an agent can weigh a peer's lesson differently from a
/// human's (additive; the tool's input schema is unchanged).
fn render_hit(conn: &Connection, sm: &memorywhale_core::ScoredMemory, explain: bool) -> String {
    let (source, real_id) = memorywhale_core::sqlite::decode_id(sm.memory.id);
    let (prov, provenance_known) = match source {
        memorywhale_core::sqlite::Source::Note => note_provenance(conn, real_id)
            .map(|p| (format!("\n  {p}"), true))
            .unwrap_or_else(|| ("\n  provenance: unknown".to_string(), false)),
        _ => (String::new(), true),
    };
    let rendered_source = sm.memory.text.trim();
    let snippet = hit_snippet(&sm.memory.text);
    // The renderer intentionally keeps only the first non-empty line. Compare
    // against the rendered source, rather than only that line, so multiline
    // memories report the omission accurately too.
    let snippet_truncated =
        rendered_source != snippet || rendered_source.chars().count() > snippet.chars().count();
    let reasons = sm.reasons();
    let reasons = if reasons.is_empty() {
        "(low-signal match)".to_string()
    } else {
        reasons.join("; ")
    };
    let mut out = format!(
        "- [{} #{}] {}{}% — {}\n  agent: {}\n  reasons: {}{}\n",
        source.tag(),
        real_id,
        if sm.ranking == memorywhale_core::Ranking::Bayesian {
            "posterior_proxy "
        } else {
            ""
        },
        sm.percent(),
        snippet,
        memorywhale_core::provenance::label(sm.memory.agent.as_deref()),
        reasons,
        prov
    );
    if explain {
        out.push_str(&format!(
            "  explanation: snippet_truncated={}, provenance_known={}\n",
            snippet_truncated, provenance_known
        ));
        for signal in &sm.signals {
            out.push_str(&format!(
                "  signal {}: applicable={}, score={:.3}, weight={:.3}, {}={:.3}; {}\n",
                signal.name,
                signal.applicable,
                signal.score,
                signal.weight,
                if sm.ranking == memorywhale_core::Ranking::Bayesian {
                    "log_odds"
                } else {
                    "contribution"
                },
                sm.term(signal),
                signal.detail
            ));
        }
    }
    out
}

/// Provenance for one remembered note, e.g. "remembered by Claude Code on
/// 2026-07-12 during session #41".
fn note_provenance(conn: &Connection, id: i64) -> Option<String> {
    conn.query_row(
        "SELECT author_kind, author_name, created_at, source_session_id
         FROM bookmarks WHERE id = ?1",
        params![id],
        |r| {
            Ok(crate::provenance_label(
                &r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?.as_deref(),
                &r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                r.get::<_, Option<i64>>(3)?,
            ))
        },
    )
    .ok()
}

/// Local diagnostics only. Neither the payload nor the MCP schema includes these.
#[derive(Default)]
pub struct SearchReview {
    pub possible_home_path: bool,
    pub possible_conflict: bool,
}

/// Inspect one existing store without initializing or migrating it. The active
/// workspace is mandatory even if a sidebar request specifies a project path.
pub fn review_search(args: &Value) -> Result<(String, SearchReview), String> {
    if !args.is_object() {
        return Err("tool arguments must be a JSON object".into());
    }
    for field in ["project", "machine"] {
        if args.get(field).is_some() && scope_arg(args, field).is_none() {
            return Err(format!("{field} must be a non-empty string"));
        }
    }
    let here = std::env::current_dir().map_err(|e| format!("workspace unavailable: {e}"))?;
    let workspace = super::scope::ScopeContext::resolved(here);
    let path = resolved_project_path(args, &workspace)?.ok_or("workspace unavailable")?;
    let mut review = SearchReview::default();
    let text = search_memory(args, Some(&path), Some(&mut review))?;
    // Check the exact rendered output, including JSON-escaped backslashes.
    review.possible_home_path = regex::Regex::new(r"(?i)(/users/|/home/|~/|[a-z]:\\+users\\+)")
        .expect("valid home directory pattern")
        .is_match(&text);
    Ok((text, review))
}

/// Reuse the contradiction heuristic on only the displayed note excerpts.
/// Another page, hidden details and truncated lines cannot influence a warning.
fn conflicting_snippets(hits: &[memorywhale_core::ScoredMemory], page: Option<usize>) -> bool {
    let (start, limit) = page.map_or((0, hits.len()), |n| (n * PAGE_SIZE, PAGE_SIZE));
    let mut notes = Vec::new();
    for hit in hits.iter().skip(start).take(limit) {
        if memorywhale_core::sqlite::decode_id(hit.memory.id).0
            != memorywhale_core::sqlite::Source::Note
        {
            continue;
        }
        let note = memorywhale_core::Memory {
            text: hit_snippet(&hit.memory.text),
            ..hit.memory.clone()
        };
        if notes
            .iter()
            .any(|prev| memorywhale_core::contradiction::inspect(prev, &note).is_some())
        {
            return true;
        }
        notes.push(note);
    }
    false
}

/// One request parser, ranker and renderer for real MCP calls and local review.
fn search_memory(
    args: &Value,
    project_path: Option<&std::path::Path>,
    review: Option<&mut SearchReview>,
) -> Result<String, String> {
    let query = args
        .get("query")
        .and_then(Value::as_str)
        .ok_or_else(|| "search_memory needs a 'query'".to_string())?;
    let project = scope_arg(args, "project");
    let machine = scope_arg(args, "machine");
    let agent = agent_arg(args)?;
    let explain = args
        .get("explain")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let mode = mode_arg(args)?;
    let ranking = ranking_arg(args)?;
    let sidebar_page = sidebar_page(args)?;
    let use_feedback = args
        .get("use_feedback")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let conn = if review.is_some() {
        crate::storage::open_read_only_snapshot(&crate::database_path()?)?
    } else {
        open()?
    };
    let now = Utc::now();
    // Unscoped (no project/machine) leaves the memory set untouched.
    let mems = crate::scope_memories(
        &conn,
        memorywhale_core::sqlite::load_memories(&conn)
            .map_err(|e| format!("failed to load memories: {e}"))?,
        project,
        project_path,
        machine,
        None,
    )?;
    let filters = crate::SearchFilters {
        agents: agent.into_iter().collect(),
        ..Default::default()
    };
    let mems = crate::filter_memories(mems, &filters);
    let mems = if let Some(mode) = mode {
        mode.apply(mems)
    } else {
        mems
    };
    let engine = memorywhale_core::engine::BuiltinEngine::new(mems).with_store_context(&conn);
    let mut q = memorywhale_core::Query::new(query, now);
    q = q.with_ranking(ranking);
    let tags = task_tags(&[project, machine]);
    if !tags.is_empty() {
        q = q.with_task(tags);
    }
    let limit = if sidebar_page.is_some() {
        PAGE_SIZE * PAGE_COUNT
    } else {
        20
    };
    let mut hits = engine.retrieve_matches(&q, limit);
    // Opt-in feedback reranking (order only; scores/explanations untouched).
    let feedback_net = if use_feedback {
        crate::feedback_rerank(&conn, &mut hits)
    } else {
        std::collections::HashMap::new()
    };
    if let Some(review) = review {
        review.possible_conflict = conflicting_snippets(&hits, sidebar_page);
    }
    if let Some(page) = sidebar_page {
        return Ok(render_sidebar(&hits, page));
    }
    if hits.is_empty() {
        return Ok(format!("(insufficient evidence: no content matches for {query:?}; try a more specific error or command)"));
    }
    let mut out = String::new();
    for sm in &hits {
        out.push_str(&render_hit(&conn, sm, explain));
        if use_feedback && explain {
            let net = feedback_net.get(&sm.memory.id).copied().unwrap_or(0);
            out.push_str(&format!("  feedback: {}\n", crate::feedback_explain(net)));
        }
    }
    Ok(out)
}

fn mode_arg(args: &Value) -> Result<Option<crate::SearchMode>, String> {
    match args.get("mode") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if !s.trim().is_empty() => {
            crate::SearchMode::parse(s.trim()).map(Some)
        }
        Some(other) => Err(format!(
            "mode must be one of evidence, lessons, recipes, failures; got {other}"
        )),
    }
}

/// Non-empty scope values as engine task tags, so task-relevance scoring can
/// fire on memories that mention the project or machine.
fn task_tags(values: &[Option<&str>]) -> Vec<String> {
    values.iter().flatten().map(|s| s.to_string()).collect()
}

/// Optional string argument, treating empty/blank as absent.
fn scope_arg<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn resolved_project_path(
    args: &Value,
    scope_context: &super::scope::ScopeContext,
) -> Result<Option<std::path::PathBuf>, String> {
    if let Some(error) = scope_context
        .workspace_error
        .as_deref()
        .filter(|_| !scope_context.requires_explicit_project_path)
    {
        return Err(format!("workspace scope unavailable: {error}"));
    }
    let root = if let Some(workspace) = scope_context.workspace.as_deref() {
        let workspace = super::scope::normalize_absolute_path(workspace)
            .map_err(|e| format!("invalid workspace scope: {e}"))?;
        if !workspace.is_dir() {
            return Err("workspace scope must point to an existing directory".to_string());
        }
        Some(workspace)
    } else {
        None
    };
    if let Some(raw) = args.get("project_path") {
        let raw = raw
            .as_str()
            .ok_or_else(|| "project_path must be a string".to_string())?
            .trim();
        if raw.is_empty() {
            return Err("project_path must not be empty".to_string());
        }
        let path = std::path::Path::new(raw);
        if !path.is_absolute() {
            return Err("project_path must be an absolute path".to_string());
        }
        let path = super::scope::normalize_absolute_path(path)
            .map_err(|e| format!("invalid project_path: {e}"))?;
        if !path.is_dir() {
            return Err("project_path must point to an existing directory".to_string());
        }
        if root.as_ref().is_some_and(|root| !path.starts_with(root)) {
            return Err("project_path must be within the active workspace".into());
        }
        return Ok(Some(path));
    }
    if scope_context.requires_explicit_project_path {
        return Err("HTTP MCP requires an explicit absolute project_path".to_string());
    }
    Ok(root)
}

/// Optional `ranking`; omitted means default. Anything but `"default"` or
/// `"bayesian"` (including a non-string) is rejected rather than ignored.
fn ranking_arg(args: &Value) -> Result<memorywhale_core::Ranking, String> {
    match args.get("ranking") {
        None | Some(Value::Null) => Ok(memorywhale_core::Ranking::Default),
        Some(Value::String(s)) => memorywhale_core::Ranking::parse(s),
        Some(other) => Err(format!("ranking must be a string, got {other}")),
    }
}

fn agent_arg(args: &Value) -> Result<Option<String>, String> {
    let Some(value) = scope_arg(args, "agent") else {
        return Ok(None);
    };
    let term = format!("agent:{value}");
    let (filters, _) = crate::parse_search_filters(&[term.as_str()])?;
    Ok(filters.agents.into_iter().next())
}

fn get_context(
    project: Option<&str>,
    project_path: Option<&std::path::Path>,
    machine: Option<&str>,
    agent: Option<String>,
) -> Result<String, String> {
    let conn = open()?;
    // Callers have always passed the tag form ("project:demo"); the column
    // holds the bare name, so accept either.
    let scope = project.map(|p| p.trim_start_matches("project:"));
    let mems = crate::scope_memories(
        &conn,
        memorywhale_core::sqlite::load_memories(&conn)
            .map_err(|e| format!("failed to load memories: {e}"))?,
        scope.filter(|s| !s.is_empty()),
        project_path,
        machine,
        None,
    )?;
    let filters = crate::SearchFilters {
        agents: agent.into_iter().collect(),
        ..Default::default()
    };
    let mems = crate::filter_memories(mems, &filters);
    let engine = memorywhale_core::engine::BuiltinEngine::new(mems).with_store_context(&conn);
    // Scope by project tag when given: it's both the query text and a task tag
    // so the task-relevance signal can fire when a memory carries the tag.
    let query = project.unwrap_or("");
    let mut q = memorywhale_core::Query::new(query, Utc::now());
    let tags = task_tags(&[project, machine]);
    if !tags.is_empty() {
        q = q.with_task(tags);
    }
    let hits = engine.retrieve(&q, 8);
    let mut out = String::from("Most relevant memory (engine-ranked):\n");
    if hits.is_empty() {
        out.push_str("(none)\n");
        return Ok(out);
    }
    for sm in &hits {
        out.push_str(&render_hit(&conn, sm, false));
    }
    Ok(out)
}

/// The directory a call is about: the one the client names, or else the one a
/// stdio server was started in.
fn directory<'a>(
    tool: &str,
    args: &'a Value,
    caller: Caller<'a>,
) -> Result<Option<&'a str>, String> {
    match args.get("cwd") {
        None | Some(Value::Null) => Ok(caller.dir),
        Some(Value::String(given)) if std::path::Path::new(given).is_absolute() => {
            Ok(Some(given.as_str()))
        }
        Some(_) => Err(format!("{tool}'s 'cwd' must be an absolute directory path")),
    }
}

/// `get_context` with `view: "playbook"`: the lessons saved for one
/// repository, as the block `mw playbook` prints. Nothing is ranked against a
/// query, so the search scopes do not apply.
fn playbook_view(
    args: &Value,
    caller: Caller<'_>,
    root: Option<&std::path::Path>,
) -> Result<String, String> {
    for scope in ["project", "machine", "agent"] {
        if args.get(scope).is_some_and(|value| !value.is_null()) {
            return Err(format!(
                "the playbook view is one repository's lessons and takes no '{scope}'; \
                 name the repository with 'cwd'"
            ));
        }
    }
    let default_dir = match root {
        Some(path) => Some(path.to_str().ok_or("workspace path is not UTF-8")?),
        None => caller.dir,
    };
    let dir = directory(
        "get_context",
        args,
        Caller {
            dir: default_dir,
            ..caller
        },
    )?
    .ok_or_else(|| {
        "the playbook view needs a 'cwd': the absolute path of a directory in the repository"
            .to_string()
    })?;
    if let Some(root) = root {
        let path = std::path::Path::new(dir);
        if !path.is_dir() || !super::scope::path_is_within_normalized(root, path) {
            return Err("playbook cwd must be an existing directory within the workspace".into());
        }
    }
    let repo = crate::repository::discover(dir)
        .ok_or_else(|| format!("{dir} is not inside a git repository, so it has no playbook"))?;
    let conn = open()?;
    let found = crate::playbook::assemble(&conn, &repo, crate::playbook::Limits::default())?;
    let mut out = crate::playbook::render(&found);
    // Which lessons this agent was given. A failed write does not cost the
    // agent its answer.
    if !caller.preview {
        let _ = crate::playbook::record_delivery(&conn, &found, &repo, caller.name);
    }
    if !found.left_out.is_empty() {
        out.push_str(&format!(
            "\n{} more lesson(s) were left out; `mw playbook --explain` in the repository says why.\n",
            found.left_out.len()
        ));
    }
    Ok(out)
}

fn remember_tool(
    text: &str,
    dir: Option<&std::path::Path>,
    client_name: Option<&str>,
) -> Result<String, String> {
    let dir = dir.map(|path| path.to_string_lossy().into_owned());
    let id = crate::remember_as(text, dir.as_deref(), "agent", client_name, None)?;
    Ok(format!(
        "Saved as memory #{id}. Future search_memory/get_context calls (yours or a teammate's) will find it."
    ))
}

/// Liveness/health summary an agent can call to confirm the store is reachable
/// and populated. Reads only counts and timestamps — never memory text — so it
/// leaks nothing beyond how much is stored and when it was last written.
fn stats(scope_context: &super::scope::ScopeContext) -> Result<String, String> {
    let path = crate::database_path()?;
    let conn = open()?;
    Ok(stats_summary(
        &conn,
        &path.display().to_string(),
        scope_context,
    ))
}

/// The stats payload as compact JSON. Counts are cheap (`COUNT(*)`, `MAX`) and
/// tolerate a fresh DB where `command_runs` doesn't exist yet: a failed query
/// (missing table) reads as zero / "none" rather than an error.
fn stats_summary(
    conn: &Connection,
    db_path: &str,
    scope_context: &super::scope::ScopeContext,
) -> String {
    let count = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0);
    let max_ts = |sql: &str| {
        conn.query_row(sql, [], |r| r.get::<_, Option<String>>(0))
            .ok()
            .flatten()
    };
    let memories =
        count("SELECT COUNT(*) FROM command_runs") + count("SELECT COUNT(*) FROM bookmarks");
    let errors =
        count("SELECT COUNT(*) FROM command_runs WHERE exit_code IS NOT NULL AND exit_code != 0");
    // ISO-8601 timestamps sort lexicographically, so the string max is the most
    // recent across both writable sources.
    let latest = [
        max_ts("SELECT MAX(created_at) FROM command_runs"),
        max_ts("SELECT MAX(created_at) FROM bookmarks"),
    ]
    .into_iter()
    .flatten()
    .max()
    .unwrap_or_else(|| "none".to_string());
    let recall = crate::recall_stats(conn);
    let machine = crate::machine_name();
    let workspace = scope_context
        .workspace
        .as_ref()
        .map(|p| p.display().to_string());
    let mut scope = json!({
        "machine": machine,
        "database": db_path,
    });
    if let Some(workspace) = &workspace {
        scope["workspace"] = json!(workspace);
    }
    json!({
        "memories": memories,
        "errors": errors,
        "latest": latest,
        "db": db_path,
        "machine": machine,
        "machine_source": crate::machine_source(),
        "hostname": crate::short_hostname(),
        "workspace": workspace,
        "workspace_source": scope_context.workspace_source,
        "workspace_error": scope_context.workspace_error,
        "scope": scope,
        "recall": {
            "hints_shown": recall.shown,
            "followed": recall.followed,
            "worked": recall.worked,
            "warnings": recall.warnings,
            "warned_then_passed": recall.warned_then_passed,
        },
    })
    .to_string()
}

/// Report whether an error the agent just hit has been seen before.
/// With a `command` we fingerprint exactly like the stored rows and read the
/// evidence-only insight (occurrences + how often a later run resolved it).
/// Without one — or on a fingerprint miss — we fall back to matching the salient
/// stderr line against past failures with LIKE, and say so plainly.
fn similar_failures_report(conn: &Connection, error_text: &str, command: Option<&str>) -> String {
    // Exact path only helps when we know the command: stored fingerprints were
    // computed WITH the real command.
    if let Some(cmd) = command {
        if let Some(fp) = crate::error_fingerprint(
            &crate::stem_for_failure(cmd, crate::salient_error_line(error_text).unwrap_or("")),
            error_text,
        ) {
            if let Ok(insight) = crate::error_insight(conn, &fp) {
                if insight.occurrences > 0 {
                    let mut out = insight.summary();
                    if let Some(ptr) = occurrence_pointer(conn, &fp) {
                        out.push('\n');
                        out.push_str(&ptr);
                    }
                    return out;
                }
            }
        }
    }
    // Fallback: best-effort text match on the salient stderr line.
    match crate::salient_error_line(error_text) {
        Some(line) => like_fallback(conn, line, command.is_none()),
        None => "(no error text to match on)".to_string(),
    }
}

/// A concrete past occurrence to go look at: the most recent run sharing this
/// fingerprint, by command_run id.
fn occurrence_pointer(conn: &Connection, fingerprint: &str) -> Option<String> {
    conn.query_row(
        "SELECT id, command, cwd FROM command_runs
         WHERE error_fingerprint = ?1 ORDER BY id DESC LIMIT 1",
        params![fingerprint],
        |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
            ))
        },
    )
    .ok()
    .map(|(id, cmd, cwd)| {
        let where_ = cwd
            .filter(|c| !c.trim().is_empty())
            .map(|c| format!(" (cwd: {c})"))
            .unwrap_or_default();
        format!("See command_run #{id}: `{cmd}`{where_}")
    })
}

/// Count failed runs whose stderr contains `line`, and point at the most recent.
/// A text match, not a fingerprint — the report says so.
fn like_fallback(conn: &Connection, line: &str, no_command: bool) -> String {
    let pattern = format!("%{}%", like_escape(line));
    let hit = conn.query_row(
        "SELECT COUNT(*), MAX(id) FROM command_runs
         WHERE exit_code IS NOT NULL AND exit_code != 0
           AND stderr LIKE ?1 ESCAPE '\\'",
        params![pattern],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?)),
    );
    let (count, last_id) = match hit {
        Ok(v) => v,
        Err(e) => return format!("(failed to search past failures: {e})"),
    };
    let why = if no_command {
        " (no command given, so this is a best-effort text match, not a fingerprint)"
    } else {
        " (no fingerprint match, so this is a best-effort text match)"
    };
    if count == 0 {
        return format!("Never seen this failure before{why}.");
    }
    let ptr = last_id
        .and_then(|id| {
            conn.query_row(
                "SELECT command, cwd FROM command_runs WHERE id = ?1",
                params![id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .ok()
            .map(|(cmd, cwd)| {
                let where_ = cwd
                    .filter(|c| !c.trim().is_empty())
                    .map(|c| format!(" (cwd: {c})"))
                    .unwrap_or_default();
                format!("\nMost recent: command_run #{id}: `{cmd}`{where_}")
            })
        })
        .unwrap_or_default();
    let times = if count == 1 {
        "once".to_string()
    } else {
        format!("{count} times")
    };
    format!("Seen a similar failure {times} by stderr text{why}.{ptr}")
}

/// Escape LIKE wildcards so a stderr line matches literally (ESCAPE '\').
fn like_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// Last non-empty line, char-capped (safe on UTF-8).
fn last_line(text: &str, max: usize) -> String {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::{Connection, OptionalExtension};

    #[test]
    fn stale_explicit_path_cannot_override_pending_roots() {
        let args = json!({"project_path": std::env::current_dir().unwrap()});
        assert!(
            resolved_project_path(&args, &super::super::scope::ScopeContext::pending())
                .unwrap_err()
                .contains("pending")
        );
    }

    #[test]
    fn project_path_must_be_an_existing_directory() {
        let file = std::env::current_exe().unwrap();
        let args = json!({"project_path": file});
        let error = resolved_project_path(&args, &super::super::scope::ScopeContext::no_roots())
            .unwrap_err();
        assert!(error.contains("existing directory"), "{error}");
    }

    #[test]
    fn relative_project_path_is_rejected() {
        let args = json!({"project_path": "../app"});
        assert!(
            resolved_project_path(&args, &super::super::scope::ScopeContext::no_roots()).is_err()
        );
    }

    #[test]
    fn invalid_project_path_types_and_empty_values_are_rejected() {
        for args in [
            json!({"project_path": 123}),
            json!({"project_path": null}),
            json!({"project_path": ""}),
            json!({"project_path": "   "}),
        ] {
            assert!(
                resolved_project_path(
                    &args,
                    &super::super::scope::ScopeContext::resolved(std::env::temp_dir())
                )
                .is_err(),
                "{args}"
            );
        }
    }

    #[test]
    fn stdio_without_roots_has_no_default_workspace() {
        for args in [
            json!({"query": "linker"}),
            json!({}),
            json!({"text": "lesson"}),
        ] {
            assert_eq!(
                resolved_project_path(&args, &super::super::scope::ScopeContext::no_roots())
                    .unwrap(),
                None
            );
        }
    }

    #[test]
    fn malformed_mode_is_an_input_error() {
        assert_eq!(mode_arg(&serde_json::json!({})), Ok(None));
        assert_eq!(mode_arg(&serde_json::json!({"mode": null})), Ok(None));
        assert_eq!(
            mode_arg(&serde_json::json!({"mode": "lessons"})),
            Ok(Some(crate::SearchMode::Lessons))
        );
        for bad in [
            serde_json::json!({"mode": ""}),
            serde_json::json!({"mode": "  "}),
            serde_json::json!({"mode": 3}),
            serde_json::json!({"mode": ["lessons"]}),
            serde_json::json!({"mode": "nope"}),
        ] {
            assert!(mode_arg(&bad).is_err(), "{bad} should be rejected");
        }
    }
    struct EnvVarGuard {
        name: &'static str,
        previous: Option<std::ffi::OsString>,
    }

    impl EnvVarGuard {
        fn set(name: &'static str, value: impl AsRef<std::ffi::OsStr>) -> Self {
            let previous = std::env::var_os(name);
            std::env::set_var(name, value);
            Self { name, previous }
        }
    }

    impl Drop for EnvVarGuard {
        fn drop(&mut self) {
            match &self.previous {
                Some(value) => std::env::set_var(self.name, value),
                None => std::env::remove_var(self.name),
            }
        }
    }

    /// A repeated-then-resolved-then-regressed timeline: the tool's formatted
    /// output must report the occurrence + resolution counts and point at a
    /// concrete run. Mirrors lib.rs's `insight_counts_occurrences_and_resolutions`.
    #[test]
    fn similar_failures_reports_counts_and_pointer() {
        let conn = Connection::open_in_memory().unwrap();
        crate::storage::initialize(&conn).unwrap();
        let err = "error[E0308]: mismatched types";
        let fp = crate::error_fingerprint("cargo", err).unwrap();
        let insert = |exit: i64, fp: Option<&str>| {
            conn.execute(
                "INSERT INTO command_runs
                    (command, argv_json, cwd, exit_code, stderr, error_fingerprint, created_at)
                 VALUES ('cargo', '[\"cargo\"]', '/tmp/proj', ?1, ?2, ?3, '')",
                params![exit, err, fp],
            )
            .unwrap();
        };
        // fail, fail, success (the fix), fail again.
        insert(101, Some(&fp));
        insert(101, Some(&fp));
        insert(0, None);
        insert(101, Some(&fp));

        // Exact path (command supplied): counts come from the fingerprint insight.
        let report = similar_failures_report(&conn, err, Some("cargo"));
        assert!(report.contains("3 times"), "occurrences: {report}");
        assert!(report.contains("2 of 3"), "resolutions: {report}");
        assert!(report.contains("command_run #"), "pointer: {report}");

        // Never-seen error is reported plainly.
        let miss = similar_failures_report(&conn, "error: something brand new", Some("cargo"));
        assert!(miss.to_lowercase().contains("never seen"), "miss: {miss}");
    }

    /// stats reflects what's in the store: total count, error subset, latest ts,
    /// and the db path — and an empty DB returns zeros/"none" without erroring.
    #[test]
    fn stats_summarizes_counts_and_empty_db() {
        // Empty DB: no tables at all → graceful zeros and "none".
        let empty = Connection::open_in_memory().unwrap();
        let out = stats_summary(
            &empty,
            "/tmp/mw.sqlite3",
            &crate::mcp::scope::ScopeContext::no_roots(),
        );
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["memories"], 0);
        assert_eq!(v["errors"], 0);
        assert_eq!(v["latest"], "none");
        assert_eq!(v["db"], "/tmp/mw.sqlite3");

        // Populated: two runs, one a failure.
        let conn = Connection::open_in_memory().unwrap();
        crate::storage::initialize(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO command_runs (command, argv_json, exit_code, created_at)
                 VALUES ('cargo build', '[]', 0, '2026-07-20T10:00:00Z');
             INSERT INTO command_runs (command, argv_json, exit_code, created_at)
                 VALUES ('cargo build', '[]', 101, '2026-07-21T10:00:00Z');",
        )
        .unwrap();
        let v: Value = serde_json::from_str(&stats_summary(
            &conn,
            "/tmp/mw.sqlite3",
            &crate::mcp::scope::ScopeContext::no_roots(),
        ))
        .unwrap();
        assert_eq!(v["memories"], 2);
        assert_eq!(v["errors"], 1);
        assert_eq!(v["latest"], "2026-07-21T10:00:00Z");
        assert_eq!(v["recall"]["hints_shown"], 0);
    }

    #[test]
    fn recent_errors_limit_names_the_budget() {
        let missing = recent_errors_limit(&json!({})).unwrap();
        assert_eq!(missing, RECENT_ERRORS_DEFAULT_LIMIT);
        assert_eq!(recent_errors_limit(&json!({"limit": 4})).unwrap(), 4);
        let low = recent_errors_limit(&json!({"limit": -1})).unwrap_err();
        assert!(low.contains("64"), "{low}");
        assert!(low.contains("-1"), "{low}");
        let high = recent_errors_limit(&json!({"limit": 10_000})).unwrap_err();
        assert!(high.contains("64"), "{high}");
        assert!(high.contains("10000"), "{high}");
    }

    #[test]
    fn explain_schema_and_default_are_backward_compatible() {
        let defs = tool_defs();
        let search = defs
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == "search_memory")
            .unwrap();
        assert_eq!(
            search["inputSchema"]["properties"]["explain"]["type"],
            "boolean"
        );
        assert!(!json!({})
            .get("explain")
            .and_then(Value::as_bool)
            .unwrap_or(false));
        assert!(!json!({"explain": "yes"})
            .get("explain")
            .and_then(Value::as_bool)
            .unwrap_or(false));
    }

    #[test]
    fn explanation_marks_multiline_omission() {
        let memory = memorywhale_core::Memory {
            id: 1,
            text: "first line\nsecond line".into(),
            created_at: Utc::now(),
            last_used: Utc::now(),
            mentions: 0,
            importance: 0.5,
            tags: vec![],
            embedding: None,
            agent: None,
        };
        let sm = memorywhale_core::ScoredMemory {
            memory,
            score: 0.5,
            signals: vec![],
            ranking: Default::default(),
        };
        let out = render_hit(&Connection::open_in_memory().unwrap(), &sm, true);
        assert!(out.contains("explanation: snippet_truncated=true"), "{out}");
        assert!(out.contains("first line"));
        assert!(!out.contains("second line"));
    }

    #[test]
    fn explain_output_is_opt_in_and_contains_signal_breakdown() {
        let memory = memorywhale_core::Memory {
            id: 3_000_000_002,
            text: "one line".into(),
            created_at: Utc::now(),
            last_used: Utc::now(),
            mentions: 1,
            importance: 0.5,
            tags: vec![],
            embedding: None,
            agent: None,
        };
        let sm = memorywhale_core::ScoredMemory {
            memory,
            score: 0.5,
            signals: vec![memorywhale_core::Signal {
                name: "similarity".into(),
                weight: 0.4,
                score: 0.5,
                applicable: true,
                detail: "matched".into(),
            }],
            ranking: memorywhale_core::Ranking::Default,
        };
        let conn = Connection::open_in_memory().unwrap();
        let default = render_hit(&conn, &sm, false);
        assert!(!default.contains("explanation:"));
        assert_eq!(default, render_hit(&conn, &sm, false));
        let explained = render_hit(&conn, &sm, true);
        assert!(explained.contains("explanation: snippet_truncated=false"));
        assert!(explained.contains("provenance_known=false"));
        assert!(explained.contains("signal similarity: applicable=true"));
        assert!(explained.contains("weight=0.400"));
        assert!(explained.contains("contribution=0.200"));
        assert!(explained.contains("matched"));

        let bayesian = memorywhale_core::ScoredMemory {
            ranking: memorywhale_core::Ranking::Bayesian,
            ..sm
        };
        let explained = render_hit(&conn, &bayesian, true);
        assert!(explained.contains("posterior_proxy 50%"), "{explained}");
        // 0.4 · logit(0.5) = 0: the log-odds term, not the weighted-mean share.
        assert!(explained.contains("log_odds=0.000"), "{explained}");
        assert!(!explained.contains("contribution="), "{explained}");
    }

    #[test]
    fn ranking_arg_rejects_unsupported_values() {
        use memorywhale_core::Ranking;
        assert_eq!(ranking_arg(&json!({})), Ok(Ranking::Default));
        assert_eq!(
            ranking_arg(&json!({"ranking": "default"})),
            Ok(Ranking::Default)
        );
        assert_eq!(
            ranking_arg(&json!({"ranking": "bayesian"})),
            Ok(Ranking::Bayesian)
        );
        assert!(ranking_arg(&json!({"ranking": "bayes"})).is_err());
        assert!(ranking_arg(&json!({"ranking": true})).is_err());
        let err = call_tool(
            "search_memory",
            &json!({
                "query": "x",
                "ranking": "posterior",
                "project_path": std::env::current_dir().unwrap()
            }),
            Caller::default(),
        )
        .unwrap_err();
        assert!(err.contains("unsupported ranking"), "{err}");
    }

    #[test]
    fn sidebar_pages_only_the_requested_project() {
        let dir = std::env::temp_dir().join(format!("mw-sidebar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        {
            let _lock = crate::TEST_ENV_LOCK.lock().unwrap();
            let _env = EnvVarGuard::set("MEMORYWHALE_DATA_DIR", &dir);
            let conn = open().unwrap();
            let workspace = std::env::current_dir().unwrap();
            for i in 0..12 {
                let path = if i == 11 { &dir } else { &workspace };
                conn.execute("INSERT INTO bookmarks (label,cwd,created_at,approved) VALUES (?1,?2,'2026-11-01T00:00:00Z',1)",
                    [format!("quasar {i}"),path.display().to_string()]).unwrap();
            }
            let search = |args| call_tool("search_memory", &args, Caller::default());
            assert!(search(json!({"query":"","view":"sidebar"})).is_err());
            let mut args = json!({"query":"quasar","view":"sidebar","project_path":workspace});
            let page = |args: &Value| {
                serde_json::from_str::<Value>(&search(args.clone()).unwrap()).unwrap()
            };
            let first = page(&args);
            let rows = first["items"].as_array().unwrap();
            assert_eq!(rows.len(), 10);
            assert_eq!(first["has_more"], true);
            args["page"] = json!(1);
            let last = page(&args);
            assert_eq!(last["items"].as_array().unwrap().len(), 1);
            assert_eq!(last["has_more"], false);
            let mut ids = std::collections::HashSet::new();
            for row in rows.iter().chain(last["items"].as_array().unwrap()) {
                assert!(ids.insert(row["id"].as_str().unwrap()));
                assert_ne!(row["snippet"], "quasar 11");
                assert!(row["source"].is_string() && row["date"].is_string());
            }
            args["query"] = json!("");
            assert_eq!(page(&args)["items"].as_array().unwrap().len(), 1);
            args["query"] = json!("xylophonium");
            args["page"] = json!(0);
            assert_eq!(page(&args)["items"], json!([]));
            for invalid in [json!(-1), json!(10), json!("0")] {
                args["page"] = invalid;
                assert!(search(args.clone()).is_err());
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn search_memory_abstains_with_a_positive_control() {
        let dir = std::env::temp_dir().join(format!("mw-mcp-abstain-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        {
            let _lock = crate::TEST_ENV_LOCK.lock().unwrap();
            let _env = EnvVarGuard::set("MEMORYWHALE_DATA_DIR", &dir);
            let conn = open().unwrap();
            let workspace = std::env::current_dir().unwrap();
            conn.execute(
                "INSERT INTO bookmarks (label, cwd, created_at, approved)
                 VALUES ('synthetic quasar repair', ?1, '2026-11-01T00:00:00Z', 1)",
                [workspace.to_string_lossy().as_ref()],
            )
            .unwrap();
            let positive = call_tool(
                "search_memory",
                &json!({"query": "quasar", "project_path": workspace}),
                Caller::default(),
            )
            .unwrap();
            assert!(positive.contains("synthetic quasar"), "{positive}");
            let negative = call_tool(
                "search_memory",
                &json!({
                    "query": "xylophonium",
                    "project_path": std::env::current_dir().unwrap()
                }),
                Caller::default(),
            )
            .unwrap();
            assert!(negative.contains("insufficient evidence"), "{negative}");
            assert!(!negative.contains("synthetic quasar"), "{negative}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn search_memory_parses_omitted_and_false_explain_through_call_tool() {
        let dir = std::env::temp_dir().join(format!("memorywhale-mcp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        {
            let _lock = crate::TEST_ENV_LOCK.lock().unwrap();
            let _env = EnvVarGuard::set("MEMORYWHALE_DATA_DIR", &dir);
            let project_path = std::env::current_dir().unwrap();
            call_tool(
                "remember",
                &json!({
                    "text": "production parser regression",
                    "project_path": project_path
                }),
                Caller::default(),
            )
            .unwrap();
            let omitted = call_tool(
                "search_memory",
                &json!({
                    "query": "production parser regression",
                    "project_path": project_path
                }),
                Caller::default(),
            )
            .unwrap();
            let explicit_false = call_tool(
                "search_memory",
                &json!({
                    "query": "production parser regression",
                    "project_path": project_path,
                    "explain": false
                }),
                Caller::default(),
            )
            .unwrap();
            assert_eq!(omitted, explicit_false);
            assert!(!omitted.contains("explanation:"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remember_files_a_lesson_under_a_directory_when_one_is_known() {
        let root = std::env::temp_dir().join(format!("memorywhale-mcp-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = |name: &str| {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            dir.canonicalize().unwrap().to_str().unwrap().to_string()
        };
        let (store, project, other, private) = (
            folder("store"),
            folder("project"),
            folder("other"),
            folder("private"),
        );
        std::fs::write(root.join("private/.mwignore"), "capture = \"off\"\n").unwrap();
        {
            let _lock = crate::TEST_ENV_LOCK.lock().unwrap();
            let _env = EnvVarGuard::set("MEMORYWHALE_DATA_DIR", std::path::Path::new(&store));
            let scope = super::super::scope::ScopeContext::resolved(root.clone());
            let saved_in = |text: &str| -> Option<String> {
                open()
                    .unwrap()
                    .query_row("SELECT cwd FROM bookmarks WHERE label = ?1", [text], |r| {
                        r.get(0)
                    })
                    .optional()
                    .unwrap()
            };
            let stdio = Caller {
                name: Some("Claude Code"),
                dir: Some(&project),
                ..Caller::default()
            };

            // Over stdio the server's own directory is the default.
            call_tool_scoped(
                "remember",
                &json!({"text": "from the server"}),
                stdio,
                &scope,
            )
            .unwrap();
            assert_eq!(saved_in("from the server"), Some(project.clone()));
            // A directory the client names wins, on either transport.
            let named = json!({
                "text": "named over stdio",
                "cwd": other,
                "project_path": root
            });
            call_tool_scoped("remember", &named, stdio, &scope).unwrap();
            assert_eq!(saved_in("named over stdio"), Some(other.clone()));
            let named = json!({
                "text": "named over http",
                "cwd": other,
                "project_path": root
            });
            call_tool_scoped(
                "remember",
                &named,
                Caller::default(),
                &super::super::scope::ScopeContext::http_required(),
            )
            .unwrap();
            assert_eq!(saved_in("named over http"), Some(other.clone()));
            // Over HTTP with none named, no directory is guessed.
            assert!(call_tool_scoped(
                "remember",
                &json!({"text": "over http"}),
                Caller::default(),
                &super::super::scope::ScopeContext::http_required(),
            )
            .is_err());
            assert_eq!(saved_in("over http"), None);
            call_tool_scoped(
                "remember",
                &json!({"text": "null", "cwd": null}),
                stdio,
                &scope,
            )
            .unwrap();
            assert_eq!(saved_in("null"), Some(project.clone()));

            // Refused, with nothing saved: a path that is not absolute, a
            // value that is not a path, and a directory with capture off.
            for cwd in [json!("some/project"), json!(7), json!("")] {
                let err = call_tool_scoped(
                    "remember",
                    &json!({"text": "refused", "cwd": cwd, "project_path": root}),
                    stdio,
                    &scope,
                )
                .unwrap_err();
                assert!(err.contains("absolute directory path"), "{err}");
            }
            let off = json!({
                "text": "refused",
                "cwd": private,
                "project_path": root
            });
            let err = call_tool_scoped("remember", &off, stdio, &scope).unwrap_err();
            assert!(err.contains("capture is off"), "{err}");
            let private_server = Caller {
                name: None,
                dir: Some(&private),
                ..Caller::default()
            };
            let err = call_tool_scoped(
                "remember",
                &json!({"text": "refused", "project_path": root}),
                private_server,
                &scope,
            )
            .unwrap_err();
            assert!(err.contains("capture is off"), "{err}");
            let count: i64 = open()
                .unwrap()
                .query_row("SELECT COUNT(*) FROM bookmarks", [], |r| r.get(0))
                .unwrap();
            assert_eq!(count, 4);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn github_view_rejects_scope_overrides_and_unresolved_roots() {
        use super::super::scope::ScopeContext;
        let caller = Caller {
            dir: Some("."),
            ..Caller::default()
        };
        let view = json!({"view":"github_pr","pr":7});
        for extra in [
            "cwd",
            "project",
            "machine",
            "agent",
            "handoff",
            "repository",
        ] {
            let mut args = view.clone();
            args[extra] = json!("other");
            assert!(call_tool("get_context", &args, caller)
                .unwrap_err()
                .contains("accepts only"));
        }
        for args in [
            json!({"view":"github_pr"}),
            json!({"view":"github_pr","pr":0}),
            json!({"view":"github_pr","pr":"7"}),
            json!({"view":"github_pr","pr":7,"head_sha":"abc"}),
            json!({"pr":7}),
            json!({"head_sha":"abc"}),
        ] {
            assert!(call_tool("get_context", &args, caller).is_err());
        }
        let err =
            call_tool_scoped("get_context", &view, caller, &ScopeContext::pending()).unwrap_err();
        assert!(err.contains("pending"));
        let root = std::env::temp_dir();
        let err = call_tool_scoped(
            "get_context",
            &view,
            caller,
            &ScopeContext::resolved(root.clone()),
        )
        .unwrap_err();
        assert!(err.contains("Git checkout"), "{err}");
        let mut explicit = view;
        explicit["project_path"] = json!(root);
        let err = call_tool_scoped(
            "get_context",
            &explicit,
            Caller::default(),
            &ScopeContext::http_required(),
        )
        .unwrap_err();
        assert!(err.contains("requires local stdio"));
    }

    #[test]
    fn the_playbook_view_says_what_it_needs_when_a_call_is_wrong() {
        let outside = std::env::temp_dir();
        let outside = outside.to_str().unwrap();
        let fails = |args: Value, caller: Caller<'_>, expected: &str| {
            let err = call_tool("get_context", &args, caller).unwrap_err();
            assert!(err.contains(expected), "{args}: {err}");
        };
        let nowhere = Caller::default();
        let stdio = Caller {
            name: None,
            dir: Some(outside),
            ..Caller::default()
        };
        fails(json!({"view": "everything"}), stdio, "must be \"playbook\"");
        fails(json!({"view": 1}), stdio, "must be \"playbook\"");
        fails(
            json!({"view": "playbook", "handoff": true}),
            stdio,
            "takes no 'handoff'",
        );
        // Over HTTP the server cannot know the repository.
        fails(json!({"view": "playbook"}), nowhere, "needs a 'cwd'");
        fails(
            json!({"view": "playbook", "cwd": "some/project"}),
            nowhere,
            "absolute directory path",
        );
        // A directory that is in no repository, as the default and when named.
        fails(
            json!({"view": "playbook"}),
            stdio,
            "not inside a git repository",
        );
        fails(
            json!({"view": "playbook", "cwd": outside}),
            nowhere,
            "not inside a git repository",
        );
        // The search scopes do not apply to one repository's lessons.
        for scope in ["project", "machine", "agent"] {
            let mut args = json!({"view": "playbook"});
            args[scope] = json!("claude");
            fails(args, stdio, &format!("takes no '{scope}'"));
        }
    }
}
