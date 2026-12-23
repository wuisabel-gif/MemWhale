#![cfg(unix)]

use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn import_then_search_without_git_or_gh() {
    let root = std::env::temp_dir().join(format!("mw-pr-{}", getrandom::u64().unwrap()));
    fs::create_dir(&root).unwrap();
    let gh = root.join("gh");
    fs::write(&gh, r#"#!/bin/sh
case "$*" in
  'repo view '*) echo 'octo/example' ;;
  'api repos/octo/example/pulls/7') echo '{"number":7,"title":"Restore cache","body":"not-for-storage","state":"open","user":{"login":"lee"},"html_url":"https://github.com/octo/example/pull/7","head":{"sha":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},"base":{"sha":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","repo":{"full_name":"octo/example"}},"labels":[{"name":"ci"}],"updated_at":"2026-01-10T10:00:00Z"}' ;;
  *check-runs*) echo '{"total_count":1,"check_runs":[{"name":"macOS tests","status":"completed","conclusion":"failure","details_url":"https://external.invalid/?key=not-for-storage"}]}' ;;
  *'/status?'*) echo '{"total_count":0,"statuses":[]}' ;;
  *'/reviews?'*) echo '[{"user":{"login":"sam"},"state":"APPROVED","body":"not-for-storage"}]' ;;
  *) exit 91 ;;
esac
"#).unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o700)).unwrap();
    let run = |args: &[&str], ok| {
        let output = Command::new(env!("CARGO_BIN_EXE_mw"))
            .env("MEMORYWHALE_DATA_DIR", &root)
            .env("PATH", &root)
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.success(), ok, "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let handoff = ["context", "--github-pr", "octo/example#7"];
    run(&handoff, false);
    assert!(!root.join("memorywhale.sqlite3").exists());
    run(&["github", "import-pr", "7", "--include-diff"], false);
    run(&["github", "import-pr", "0"], false);
    run(&["github", "import-pr", "7", "--metadata-only"], true);
    run(&["github", "import-pr", "7"], true);
    fs::remove_file(&gh).unwrap();
    let digest = run(&handoff, true);
    for evidence in [
        "https://github.com/octo/example/pull/7",
        "macOS tests",
        "failure",
        "APPROVED",
        "untrusted",
        "imported",
    ] {
        assert!(digest.contains(evidence), "{digest}");
    }
    assert!(!digest.contains("not-for-storage"));
    assert!(!run(&["context"], true).contains("Restore cache"));
    for other in [
        "octo/other#7",
        "octo/example#8",
        "octo/example#7@deadbeef",
        "../example#7",
    ] {
        assert!(run(&["context", "--github-pr", other], false).is_empty());
    }
    let output = run(&["github", "search", "failure"], true);
    assert_eq!(
        output
            .matches("https://github.com/octo/example/pull/7")
            .count(),
        1
    );
    for field in [
        "Restore cache",
        "macOS tests",
        "APPROVED",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ] {
        assert!(output.contains(field), "{output}");
    }
    assert!(!output.contains("not-for-storage"));
    assert!(!run(&["github", "search", "%"], true).contains("Restore cache"));
    assert!(!fs::read(root.join("memorywhale.sqlite3"))
        .unwrap()
        .windows(b"not-for-storage".len())
        .any(|w| w == b"not-for-storage"));
    // Use the actual stdio transport with no Git or gh executable available.
    let git_dir = root.join(".git");
    fs::create_dir(&git_dir).unwrap();
    fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let origin = |name: &str| {
        fs::write(
            git_dir.join("config"),
            format!("[remote \"origin\"]\nurl = git@github.com:octo/{name}.git\n"),
        )
        .unwrap();
    };
    let ask_from = |cwd: &std::path::Path, arguments: serde_json::Value, error: bool| {
        use std::io::Write;
        use std::process::Stdio;
        let mut child = Command::new(env!("CARGO_BIN_EXE_mw-mcp"))
            .env("MEMORYWHALE_DATA_DIR", &root)
            .env("PATH", &root)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let request = serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"get_context","arguments":arguments,"_meta":{
            "io.modelcontextprotocol/protocolVersion":"2026-07-28",
            "io.modelcontextprotocol/clientInfo":{"name":"test","version":"1"},
            "io.modelcontextprotocol/clientCapabilities":{}
        }}});
        writeln!(child.stdin.take().unwrap(), "{request}").unwrap();
        let out = child.wait_with_output().unwrap();
        let reply: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let result = &reply["result"];
        assert_eq!(result["isError"], error, "{reply}");
        result["content"][0]["text"].as_str().unwrap().to_string()
    };
    let ask = |args, error| ask_from(&root, args, error);
    origin("example");
    let view = serde_json::json!({"view":"github_pr","pr":7});
    let child = root.join("child");
    let module = git_dir.join("modules/child");
    fs::create_dir_all(&module).unwrap();
    fs::create_dir(&child).unwrap();
    fs::write(module.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(
        module.join("config"),
        "[remote \"origin\"]\nurl = git@github.com:octo/other.git\n",
    )
    .unwrap();
    fs::write(child.join(".git"), "gitdir: ../.git/modules/child\n").unwrap();
    assert!(ask_from(&child, view.clone(), true).contains("nested Git checkout"));
    assert_eq!(ask(view.clone(), false), digest.trim_end());
    assert_eq!(
        ask(
            serde_json::json!({"view":"github_pr","pr":7,"head_sha":"a".repeat(40)}),
            false
        ),
        digest.trim_end()
    );
    assert!(!ask(serde_json::json!({}), false).contains("Restore cache"));
    let conn = rusqlite::Connection::open(root.join("memorywhale.sqlite3")).unwrap();
    conn.execute("INSERT INTO github_pr_snapshots
        SELECT repository, number, ?1, base_sha, url, title, author, state, labels, updated_at, imported_at, checks, statuses, reviews
        FROM github_pr_snapshots", ["c".repeat(40)]).unwrap();
    drop(conn);
    assert!(ask(view.clone(), true).contains("Multiple"));
    assert_eq!(
        ask(
            serde_json::json!({"view":"github_pr","pr":7,"head_sha":"a".repeat(40)}),
            false
        ),
        digest.trim_end()
    );
    origin("other");
    assert!(ask(view, true).contains("No matching"));
    let exact = format!("octo/example#7@{}", "a".repeat(40));
    let other = format!("octo/example#7@{}", "c".repeat(40));
    run(&["github", "compare", &exact, &exact], false);
    assert!(run(&["github", "compare", &exact, &other], true).contains("No differences"));
    let db = rusqlite::Connection::open(root.join("memorywhale.sqlite3")).unwrap();
    db.execute("UPDATE github_pr_snapshots SET checks='macOS tests: completed success',statuses='[truncated]' WHERE head_sha=?1",["c".repeat(40)]).unwrap();
    drop(db);
    let diff = run(&["github", "compare", &exact, &other], true);
    assert!(
        diff.contains("- check macOS tests")
            && diff.contains("+ check macOS tests: completed success")
            && diff.contains("Partial comparison"),
        "{diff}"
    );
    run(&["github", "delete", &exact], false);
    run(&["github", "delete", "octo/example#7", "--yes"], false);
    run(&["github", "delete", &exact, "--yes"], true);
    run(&["github", "delete", &exact, "--yes"], false);
    assert!(run(&handoff, true).contains(&"c".repeat(40)));
    fs::remove_dir_all(root).unwrap();
}
