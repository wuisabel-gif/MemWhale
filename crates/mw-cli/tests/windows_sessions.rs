//! Native Windows session recording (ConPTY): `mw --shell cmd` records a real
//! cmd session fed from a pipe, and the stored row, transcript, capture gate,
//! MW_RECORDING guard and `mw discard` behave like the Unix `script` path.
#![cfg(windows)]

use rusqlite::Connection;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

fn sandbox(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-winsession-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("data")).unwrap();
    fs::create_dir_all(dir.join("work")).unwrap();
    dir
}

/// Run `mw <args>` in `dir/work`, typing `input` into the recorded shell, and
/// kill it if it is still running after a minute.
fn run_mw(dir: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mw"))
        .args(args)
        .current_dir(dir.join("work"))
        .env("MEMORYWHALE_DATA_DIR", dir.join("data"))
        .env("HOME", dir)
        .env_remove("MW_RECORDING")
        .env_remove("MW_TRANSCRIPT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mw");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("mw did not finish: {:?}", child.wait_with_output());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    child.wait_with_output().unwrap()
}

/// (shell, status, transcript, transcript_path) of every stored session.
fn sessions(dir: &Path) -> Vec<(String, String, String, String)> {
    let db = dir.join("data").join("memorywhale.sqlite3");
    if !db.exists() {
        return Vec::new();
    }
    // Polled while mw may still be creating the store: a file without its
    // tables yet (or briefly locked) reads as no sessions so far.
    let Ok(conn) = Connection::open(db) else {
        return Vec::new();
    };
    let Ok(mut stmt) =
        conn.prepare("SELECT shell, status, transcript, transcript_path FROM sessions ORDER BY id")
    else {
        return Vec::new();
    };
    stmt.query_map([], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
    })
    .map(|rows| rows.filter_map(Result::ok).collect())
    .unwrap_or_default()
}

#[test]
fn records_a_cmd_session_with_its_output_and_exit_code() {
    let dir = sandbox("record");
    // %MW_RECORDING% only expands to 1 in the output if the guard reached the
    // shell; the echoed command line itself still shows the raw variable.
    let out = run_mw(
        &dir,
        &["--shell", "cmd", "--notes", "project:winsession"],
        "echo MW_MARK_%MW_RECORDING%\r\nexit 7\r\n",
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{out:?}");
    assert!(stderr.contains("shell exited with code 7"), "{stderr}");
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("MW_MARK_1"),
        "output is relayed to the terminal: {out:?}"
    );

    let rows = sessions(&dir);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let (shell, status, transcript, path) = &rows[0];
    assert_eq!(shell, "cmd");
    assert_eq!(status, "finished");
    // Cleaned: escape sequences gone, the marker on a line of its own.
    assert!(!transcript.contains('\x1b'), "{transcript:?}");
    assert!(
        transcript.lines().any(|line| line.trim() == "MW_MARK_1"),
        "{transcript:?}"
    );
    let raw = fs::read(path).expect("raw transcript kept on disk");
    assert!(String::from_utf8_lossy(&raw).contains("MW_MARK_1"));
}

#[test]
fn live_session_is_finalized_when_the_shell_exits() {
    let dir = sandbox("live");
    let out = run_mw(
        &dir,
        &["--live", "--shell", "cmd"],
        "echo LIVE_MARK_%MW_RECORDING%\r\nexit 0\r\n",
    );
    assert!(out.status.success(), "{out:?}");
    let rows = sessions(&dir);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].1, "finished");
    assert!(rows[0].2.contains("LIVE_MARK_1"), "{rows:?}");
}

#[test]
fn capture_off_runs_the_shell_but_records_nothing() {
    let dir = sandbox("off");
    fs::write(dir.join("work").join(".mwignore"), "capture = \"off\"\n").unwrap();
    let out = run_mw(&dir, &["--shell", "cmd"], "echo OFF_MARK\r\nexit 3\r\n");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{out:?}");
    assert!(stderr.contains("capture is OFF"), "{stderr}");
    assert!(sessions(&dir).is_empty());
    let saved = dir.join("data").join("sessions");
    assert!(
        !saved.exists() || fs::read_dir(&saved).unwrap().next().is_none(),
        "no transcript may be written"
    );
}

#[test]
fn mw_discard_inside_the_session_saves_nothing() {
    let dir = sandbox("discard");
    let mw = env!("CARGO_BIN_EXE_mw");
    let out = run_mw(
        &dir,
        &["--shell", "cmd"],
        &format!("\"{mw}\" discard\r\nexit 0\r\n"),
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{out:?}");
    assert!(stderr.contains("session discarded"), "{stderr}");
    assert!(sessions(&dir).is_empty());
    let saved = dir.join("data").join("sessions");
    assert!(
        fs::read_dir(&saved).unwrap().next().is_none(),
        "transcript removed"
    );
}

/// Equivalent of the Unix parent-death test: the terminal process that started
/// `mw --live` dies, and the row must be finalized `interrupted` right away
/// instead of staying `recording` until the next dashboard start.
#[test]
fn live_session_is_interrupted_when_its_parent_dies() {
    let dir = sandbox("parent");
    let mw = env!("CARGO_BIN_EXE_mw");
    // cmd stands in for the terminal's shell; its stdin pipe stays open so the
    // recorded shell keeps waiting for input.
    let mut parent = Command::new("cmd")
        .args(["/d", "/c", mw, "--live", "--shell", "cmd"])
        .current_dir(dir.join("work"))
        .env("MEMORYWHALE_DATA_DIR", dir.join("data"))
        .env("HOME", &dir)
        .env_remove("MW_RECORDING")
        .env_remove("MW_TRANSCRIPT")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn cmd");
    let mut input = parent.stdin.take().unwrap();
    input.write_all(b"echo BEFORE_KILL\r\n").unwrap();

    let wait_for = |want: &str| {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let rows = sessions(&dir);
            if rows.first().is_some_and(|row| row.1 == want) {
                return rows;
            }
            assert!(Instant::now() < deadline, "never reached {want}: {rows:?}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let transcript = PathBuf::from(&wait_for("recording")[0].3);
    let deadline = Instant::now() + Duration::from_secs(30);
    while !fs::read(&transcript)
        .map(|raw| String::from_utf8_lossy(&raw).contains("BEFORE_KILL"))
        .unwrap_or(false)
    {
        assert!(
            Instant::now() < deadline,
            "shell output never reached the transcript"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    parent.kill().unwrap();
    let _ = parent.wait();
    let rows = wait_for("interrupted");
    assert!(rows[0].2.contains("BEFORE_KILL"), "{rows:?}");
    drop(input);
}
