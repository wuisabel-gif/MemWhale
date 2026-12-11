//! `mw integrate claude --on <host>`: give Claude Code the memory of another
//! machine by registering that machine's `mw-mcp` through `ssh` as a second
//! user-scoped MCP server, named `memorywhale-<host>`.
//!
//! MCP is stdio, so `ssh host /path/to/mw-mcp` is a complete server command.
//! The path is spelled out because a non-interactive ssh has no shell startup
//! `PATH`, and the key is checked first because the agent cannot type a
//! password.

use std::io::ErrorKind;
use std::process::Command;

use serde_json::Value;

use super::{user_scoped_mcp_entry, McpOutcome};

const USAGE: &str = "usage: mw integrate claude --on <host> [--revert]";

pub(super) fn cli(args: &[String]) -> Result<(), String> {
    let (host, revert) = parse(args)?;
    let name = server_name(&host);
    if revert {
        return match remove(&name) {
            McpOutcome::Changed => {
                println!("MemoryWhale on {host} removed from Claude Code: `{name}` unregistered.");
                Ok(())
            }
            McpOutcome::Unchanged => {
                println!("Claude Code has no `{name}` server; nothing to remove.");
                Ok(())
            }
            McpOutcome::CliMissing => Err(format!(
                "the Claude Code CLI is not on PATH; run: claude mcp remove --scope user {name}"
            )),
            McpOutcome::Failed => Err(format!(
                "`claude mcp remove` failed; run it yourself: claude mcp remove --scope user {name}"
            )),
        };
    }
    let (path, version) = probe(&host)?;
    match register(&name, &host, &path) {
        outcome @ (McpOutcome::Changed | McpOutcome::Unchanged) => {
            if matches!(outcome, McpOutcome::Unchanged) {
                println!("MemoryWhale on {host} was already in Claude Code; nothing changed.");
            } else {
                println!("MemoryWhale on {host} added to Claude Code.");
            }
            println!("  server:   {name} (user scope)");
            println!("  command:  ssh {host} {path}");
            println!("  there:    {version}");
            println!(
                "Claude Code now has two memory servers. Tools on `{name}` answer from {host}'s store \
                 and `remember` on it writes there. Commands still record on this machine; \
                 `mw pull {host}` brings its store here."
            );
            Ok(())
        }
        McpOutcome::CliMissing => Err(format!(
            "{host} is ready ({version} at {path}), but the Claude Code CLI is not on PATH. Run:\n  claude mcp add --scope user --transport stdio {name} -- ssh {host} {path}"
        )),
        McpOutcome::Failed => Err(format!(
            "{host} is ready ({version} at {path}), but `claude mcp add` failed. Run it yourself:\n  claude mcp add --scope user --transport stdio {name} -- ssh {host} {path}"
        )),
    }
}

/// `--on <host>` plus an optional `--revert`, in any order; nothing else.
fn parse(args: &[String]) -> Result<(String, bool), String> {
    let mut host = None;
    let mut revert = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--on" => {
                let value = it.next().ok_or_else(|| USAGE.to_string())?;
                if value.is_empty() || value.starts_with('-') || host.is_some() {
                    return Err(USAGE.to_string());
                }
                host = Some(value.clone());
            }
            "--revert" => revert = true,
            _ => return Err(USAGE.to_string()),
        }
    }
    host.map(|host| (host, revert))
        .ok_or_else(|| USAGE.to_string())
}

/// `memorywhale-<host>`, with `user@` dropped and anything a server name
/// should not hold replaced by `-`.
fn server_name(host: &str) -> String {
    let bare = host.rsplit('@').next().unwrap_or(host);
    let clean: String = bare
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("memorywhale-{clean}")
}

/// Reach the host with a key and find `mw-mcp` there: its absolute path and
/// what it answers to `--version`. Nothing is installed or copied.
fn probe(host: &str) -> Result<(String, String), String> {
    // `mw-mcp` itself says nothing to `--version`; the `mw` beside it does.
    let find = "p=$(command -v mw-mcp 2>/dev/null); [ -n \"$p\" ] || { [ -x \"$HOME/.local/bin/mw-mcp\" ] && p=\"$HOME/.local/bin/mw-mcp\"; }; [ -n \"$p\" ] && printf '%s\\n' \"$p\" && { \"$(dirname \"$p\")/mw\" --version 2>/dev/null || echo 'mw (version unknown)'; }";
    let out = Command::new("ssh")
        .args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=10", host, find])
        .output()
        .map_err(|err| format!("could not start ssh: {err}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    if out.status.code() == Some(255) {
        return Err(format!(
            "could not reach {host} with a key (the agent cannot type a password). Check: ssh -o BatchMode=yes {host} true\n{}",
            stderr.trim()
        ));
    }
    // The login shell may print a banner; the path is the first absolute
    // line and the version is the line after it.
    let mut lines = stdout
        .lines()
        .map(str::trim)
        .skip_while(|l| !l.starts_with('/'));
    match (lines.next(), lines.next()) {
        (Some(path), Some(version)) if version.starts_with("mw") => {
            Ok((path.to_string(), version.to_string()))
        }
        _ => Err(format!(
            "mw-mcp is not installed on {host} (looked on PATH and in ~/.local/bin). Install MemoryWhale there first.\n{}",
            stderr.trim()
        )),
    }
}

fn remote_entry_matches(entry: &Value, host: &str, path: &str) -> bool {
    let Some(server) = entry.as_object() else {
        return false;
    };
    if server.contains_key("url") {
        return false;
    }
    match server.get("type") {
        None => {}
        Some(Value::String(kind)) if kind == "stdio" => {}
        Some(_) => return false,
    }
    server.get("command").and_then(Value::as_str) == Some("ssh")
        && server
            .get("args")
            .and_then(Value::as_array)
            .is_some_and(|args| {
                args.iter().map(Value::as_str).collect::<Vec<_>>() == [Some(host), Some(path)]
            })
}

fn claude(args: &[&str]) -> McpOutcome {
    match Command::new("claude").args(args).status() {
        Ok(status) if status.success() => McpOutcome::Changed,
        Err(err) if err.kind() == ErrorKind::NotFound => McpOutcome::CliMissing,
        _ => McpOutcome::Failed,
    }
}

fn register(name: &str, host: &str, path: &str) -> McpOutcome {
    match user_scoped_mcp_entry(name) {
        Some(entry) if remote_entry_matches(&entry, host, path) => return McpOutcome::Unchanged,
        Some(_) => {
            if let outcome @ (McpOutcome::CliMissing | McpOutcome::Failed) =
                claude(&["mcp", "remove", "--scope", "user", name])
            {
                return outcome;
            }
        }
        None => {}
    }
    claude(&[
        "mcp",
        "add",
        "--scope",
        "user",
        "--transport",
        "stdio",
        name,
        "--",
        "ssh",
        host,
        path,
    ])
}

fn remove(name: &str) -> McpOutcome {
    if user_scoped_mcp_entry(name).is_none() {
        return McpOutcome::Unchanged;
    }
    claude(&["mcp", "remove", "--scope", "user", name])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn parse_takes_a_host_and_an_optional_revert_in_any_order() {
        assert_eq!(
            parse(&args(&["--on", "laptop"])).unwrap(),
            ("laptop".into(), false)
        );
        assert_eq!(
            parse(&args(&["--revert", "--on", "me@laptop"])).unwrap(),
            ("me@laptop".into(), true)
        );
        for bad in [
            vec!["--on"],
            vec!["--on", "--revert"],
            vec!["--on", "-v"],
            vec!["--on", "a", "--on", "b"],
            vec!["--on", "a", "extra"],
            vec!["--revert"],
        ] {
            assert_eq!(parse(&args(&bad)).unwrap_err(), USAGE, "{bad:?}");
        }
    }

    #[test]
    fn server_name_is_the_bare_host_made_safe() {
        assert_eq!(server_name("laptop"), "memorywhale-laptop");
        assert_eq!(server_name("me@jetson.local"), "memorywhale-jetson.local");
        assert_eq!(server_name("10.0.0.7"), "memorywhale-10.0.0.7");
        assert_eq!(server_name("a b/c"), "memorywhale-a-b-c");
    }

    #[test]
    fn remote_entry_matches_only_the_ssh_command_for_that_host_and_path() {
        let good: Value = serde_json::from_str(
            r#"{"type":"stdio","command":"ssh","args":["laptop","/home/me/.local/bin/mw-mcp"]}"#,
        )
        .unwrap();
        assert!(remote_entry_matches(
            &good,
            "laptop",
            "/home/me/.local/bin/mw-mcp"
        ));
        assert!(!remote_entry_matches(
            &good,
            "other",
            "/home/me/.local/bin/mw-mcp"
        ));
        assert!(!remote_entry_matches(&good, "laptop", "/usr/bin/mw-mcp"));
        for bad in [
            r#"{"command":"mw-mcp"}"#,
            r#"{"command":"ssh","args":["laptop"]}"#,
            r#"{"type":"http","url":"http://x","command":"ssh","args":["laptop","/p"]}"#,
            r#"{"type":"sse","command":"ssh","args":["laptop","/p"]}"#,
        ] {
            let entry: Value = serde_json::from_str(bad).unwrap();
            assert!(!remote_entry_matches(&entry, "laptop", "/p"), "{bad}");
        }
    }
}
