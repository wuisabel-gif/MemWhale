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
    fs::remove_dir_all(root).unwrap();
}
