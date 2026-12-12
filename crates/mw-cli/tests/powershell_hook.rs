//! Live test of the PowerShell capture hook (`shell/memorywhale.ps1`) in
//! Windows PowerShell. Each step adds a history entry, runs a command, then
//! calls `prompt` as an interactive session would, and the rows the hook's
//! background `mw-remember` writes are read back from a throwaway store.
#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

fn sandbox(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "mw-pwsh-hook-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(dir.join("home")).unwrap();
    dir
}

/// One step: the history line the hook should record, then the command that
/// actually runs (history text is free-form, so quoting cases go there).
const SCRIPT: &str = r#"
param($Hook, $Bin)
$env:Path = "$Bin;$env:Path"
. $Hook
function Step($line, [scriptblock] $run) {
    $t = Get-Date
    Add-History -InputObject ([pscustomobject]@{
        CommandLine = $line; ExecutionStatus = 'Completed'
        StartExecutionTime = $t; EndExecutionTime = $t })
}
Step 'Get-Item "C:\mw missing 746\" -Force'
Get-Item 'C:\mw-missing-746' -ErrorAction SilentlyContinue
$null = prompt
Step 'cmd /c exit 3'
cmd /c exit 3
$null = prompt
Step 'Get-Date'
Get-Date | Out-Null
$null = prompt
Step 'Remove-Item missing-after-native'
Remove-Item 'C:\mw-missing-746-b' -ErrorAction SilentlyContinue
$null = prompt
"#;

#[derive(Debug)]
struct Row {
    argv: Vec<String>,
    exit_code: Option<i64>,
    notes: String,
    stderr: String,
}

fn rows(data: &Path) -> Vec<Row> {
    let db = data.join("memorywhale.sqlite3");
    if !db.exists() {
        return Vec::new();
    }
    let Ok(conn) = rusqlite::Connection::open(&db) else {
        return Vec::new();
    };
    let Ok(mut stmt) = conn.prepare("SELECT argv_json, exit_code, notes, stderr FROM command_runs")
    else {
        return Vec::new();
    };
    stmt.query_map([], |row| {
        let argv: String = row.get(0)?;
        Ok(Row {
            argv: serde_json::from_str(&argv).unwrap_or_default(),
            exit_code: row.get(1)?,
            notes: row.get(2)?,
            stderr: row.get(3)?,
        })
    })
    .map(|mapped| mapped.filter_map(Result::ok).collect())
    .unwrap_or_default()
}

#[test]
fn hook_records_exact_commands_exit_codes_and_powershell_error_text() {
    let dir = sandbox("errors");
    let data = dir.join("data");
    let script = dir.join("steps.ps1");
    fs::write(&script, SCRIPT).unwrap();
    let hook = Path::new(env!("CARGO_MANIFEST_DIR")).join("shell/memorywhale.ps1");
    let bin = Path::new(env!("CARGO_BIN_EXE_mw-remember"))
        .parent()
        .unwrap();

    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script)
        .arg("-Hook")
        .arg(&hook)
        .arg("-Bin")
        .arg(bin)
        .current_dir(&dir)
        .env("HOME", dir.join("home"))
        .env("MEMORYWHALE_DATA_DIR", &data)
        .env_remove("MW_HOOK_OFF")
        .env_remove("MW_RECORDING")
        .output()
        .expect("run powershell");
    assert!(
        out.status.success(),
        "powershell failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // mw-remember runs detached; wait for all four rows.
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut found = rows(&data);
    while found.len() < 4 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(200));
        found = rows(&data);
    }
    let by_command = |command: &str| {
        found
            .iter()
            .find(|row| row.argv == [command])
            .unwrap_or_else(|| panic!("no row recorded exactly as {command:?}: {found:#?}"))
    };

    // Spaces, quotes and a trailing backslash survive as one argument, and
    // the notes stay one argument too.
    let missing = by_command(r#"Get-Item "C:\mw missing 746\" -Force"#);
    assert_eq!(missing.exit_code, Some(1));
    assert!(missing.notes.starts_with("shell hook dur:"), "{missing:?}");
    assert!(missing.stderr.contains("C:\\mw-missing-746"), "{missing:?}");
    assert!(
        missing.stderr.contains(
            "FullyQualifiedErrorId : PathNotFound,Microsoft.PowerShell.Commands.GetItemCommand"
        ),
        "{missing:?}"
    );

    // A native failure keeps its real exit code; its stderr is not visible
    // to a prompt hook, so none is invented.
    let native = by_command("cmd /c exit 3");
    assert_eq!(native.exit_code, Some(3));
    assert_eq!(native.stderr, "");

    // The stale $LASTEXITCODE from cmd is not reused for later commands.
    let ok = by_command("Get-Date");
    assert_eq!(ok.exit_code, Some(0));
    assert_eq!(ok.stderr, "");

    let removed = by_command("Remove-Item missing-after-native");
    assert_eq!(removed.exit_code, Some(1));
    assert!(
        removed.stderr.contains("C:\\mw-missing-746-b"),
        "{removed:?}"
    );
    // Only this command's error, not the earlier Get-Item one.
    assert!(!removed.stderr.contains("GetItemCommand"), "{removed:?}");

    let _ = fs::remove_dir_all(&dir);
}
