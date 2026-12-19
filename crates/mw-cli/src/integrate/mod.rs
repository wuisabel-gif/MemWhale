//! Agent integrations installed by `mw integrate`.

mod capture_doctor;
mod files;
mod report;
mod skill_files;

pub mod claude;
pub mod hermes;
pub mod hook_capture;
pub mod mcp_client;
pub mod pi;
pub mod portable;
pub mod rho;

pub(crate) const SKILL: &str = include_str!("../../integrate/SKILL.md");

/// Claude Code, Rho, Codex, Cursor, Gemini CLI, and Pi integration status for
/// `mw doctor`, with what the database shows each client actually captured
/// when `conn` is available.
pub fn render_doctor_reports(mcp_stdio_ok: bool, conn: Option<&rusqlite::Connection>) -> String {
    report::render_reports(&doctor_reports(mcp_stdio_ok, conn))
}

/// Status-only counterpart to the text report. Client identifiers are static.
pub fn doctor_json(mcp_stdio_ok: bool, conn: Option<&rusqlite::Connection>) -> serde_json::Value {
    serde_json::Value::Object(
        doctor_reports(mcp_stdio_ok, conn)
            .iter()
            .map(|r| (r.client.to_owned(), r.status_json()))
            .collect(),
    )
}

fn doctor_reports(
    mcp_stdio_ok: bool,
    conn: Option<&rusqlite::Connection>,
) -> Vec<report::IntegrationReport> {
    let mut reports = inspect_clients(mcp_stdio_ok);
    if let Some(conn) = conn {
        for report in reports.iter_mut().filter(|r| r.detected) {
            report.observed = observed(conn, report.client);
        }
    }
    reports
}

/// The newest captured command from `agent` (the client name is its agent
/// identifier) and how many of its recent rows carried an exit code.
fn observed(conn: &rusqlite::Connection, agent: &str) -> Option<report::Observed> {
    let last: Option<String> = conn
        .query_row(
            "SELECT created_at FROM command_runs WHERE agent = ?1 ORDER BY id DESC LIMIT 1",
            [agent],
            |r| r.get(0),
        )
        .ok();
    let Some(last) = last else {
        return Some(report::Observed::Never);
    };
    let (recent, with_exit): (u32, u32) = conn
        .query_row(
            "SELECT COUNT(*), COALESCE(SUM(exit_code IS NOT NULL), 0) FROM
               (SELECT exit_code FROM command_runs WHERE agent = ?1 ORDER BY id DESC LIMIT 20)",
            [agent],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok()?;
    Some(report::Observed::Seen {
        age: crate::relative_age(&last),
        recent,
        with_exit,
    })
}

fn inspect_clients(mcp_stdio_ok: bool) -> Vec<report::IntegrationReport> {
    vec![
        claude::doctor_report(mcp_stdio_ok),
        rho::doctor_report(mcp_stdio_ok),
        capture_doctor::doctor_report("Codex", "codex", "codex --capture", ".codex", mcp_stdio_ok),
        capture_doctor::doctor_report(
            "Cursor",
            "cursor",
            "cursor --capture",
            ".cursor",
            mcp_stdio_ok,
        ),
        capture_doctor::doctor_report(
            "Gemini CLI",
            "gemini",
            "gemini --capture",
            ".gemini",
            mcp_stdio_ok,
        ),
        pi::doctor_report(mcp_stdio_ok),
    ]
}

/// One detected client and the setup suggestion that applies to it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct OnboardEntry {
    /// Stable client ID, as accepted by `mw integrate`.
    pub client: &'static str,
    pub title: &'static str,
    /// `configured`, `unconfigured`, `stale`, or `unknown` (config unreadable,
    /// or not inspected for this client).
    pub mcp: &'static str,
    /// Setup command for this client, or `None` when MCP is already configured.
    pub suggested_command: Option<String>,
    pub features: &'static str,
}

fn hermes_detected() -> bool {
    files::command_on_path("hermes")
        || std::env::var_os("HERMES_HOME").is_some_and(|s| !s.is_empty())
        || crate::home_dir().is_some_and(|h| h.join(".hermes").is_dir())
}

/// Detected clients, shared by the text and JSON views of `mw onboard`.
/// Reads configuration only; never writes or starts a client.
fn onboard_entries() -> Vec<OnboardEntry> {
    let mut entries = Vec::new();
    for client in inspect_clients(false).into_iter().filter(|r| r.detected) {
        let mcp = match client.mcp {
            report::McpStatus::Configured { .. } => "configured",
            report::McpStatus::NotConfigured => "unconfigured",
            report::McpStatus::Stale => "stale",
            report::McpStatus::Unreadable => "unknown",
        };
        let features = match client.client {
            "claude" | "rho" => "MCP, capture hook and skill",
            _ => "MCP only",
        };
        entries.push(OnboardEntry {
            client: client.client,
            title: client.title,
            mcp,
            suggested_command: (mcp != "configured")
                .then(|| format!("mw integrate {}", client.client)),
            features,
        });
    }
    if hermes_detected() {
        // Hermes configuration is not inspected, so its MCP state is unknown.
        entries.push(OnboardEntry {
            client: "hermes",
            title: "Hermes",
            mcp: "unknown",
            suggested_command: Some("mw integrate hermes".to_string()),
            features: "MCP only",
        });
    }
    entries
}

/// Suggest explicit installation commands without touching client configuration.
pub fn onboard() {
    println!("Detected agents · choose one command to grant MemoryWhale tool access");
    let entries = onboard_entries();
    for entry in &entries {
        match &entry.suggested_command {
            None => println!(
                "  {:14} MCP already configured · verify with mw doctor",
                entry.title
            ),
            Some(command) => println!("  {:14} {command:<22}  {}", entry.title, entry.features),
        }
    }
    if entries.is_empty() {
        println!("  No supported client detected. Try mw --help for manual integration options.");
    }
    println!("No settings changed. Run mw preview to inspect a context response, or mw doctor to check existing connections.");
}

/// `mw onboard --json`: the same detection as [`onboard`], as a stable JSON
/// object. Contains client IDs and states only; no paths, tokens or config text.
pub fn onboard_json() -> String {
    serde_json::json!({
        "clients": onboard_entries(),
        "settings_changed": false,
    })
    .to_string()
}

#[cfg(test)]
mod observed_tests {
    use super::*;

    #[test]
    fn observed_separates_configured_from_seen() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::storage::initialize(&conn).unwrap();
        assert_eq!(observed(&conn, "codex"), Some(report::Observed::Never));

        let now = chrono::Utc::now().to_rfc3339();
        for exit in [Some(1), None, Some(0)] {
            conn.execute(
                "INSERT INTO command_runs (command, argv_json, exit_code, created_at, agent)
                 VALUES ('x', '[\"x\"]', ?1, ?2, 'gemini')",
                rusqlite::params![exit, now],
            )
            .unwrap();
        }
        let Some(report::Observed::Seen {
            age,
            recent,
            with_exit,
        }) = observed(&conn, "gemini")
        else {
            panic!("gemini rows not seen");
        };
        assert_eq!((age.as_str(), recent, with_exit), ("just now", 3, 2));

        let mut never = report::IntegrationReport::capture_client(
            "Codex",
            "codex",
            "codex --capture",
            report::McpStatus::NotConfigured,
            report::PieceStatus::Installed,
        );
        never.observed = Some(report::Observed::Never);
        assert!(never
            .render()
            .contains("trust the hook with /hooks in Codex"));
    }
}
