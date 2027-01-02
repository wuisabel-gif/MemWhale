//! End-to-end check of the lightweight shell-hook capture tier.
//!
//! Installs hooks into a sandbox HOME, runs a real `bash -i`, and asserts what
//! landed (and what didn't) in the sandbox database.
// The bash helpers are only used by the Unix-only live tests.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn sandbox(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-hooks-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("bin")).unwrap();
    fs::create_dir_all(dir.join("data")).unwrap();
    fs::create_dir_all(dir.join("work")).unwrap();
    // mw-remember must be reachable as that exact name on PATH.
    let src = PathBuf::from(env!("CARGO_BIN_EXE_mw-remember"));
    fs::copy(&src, dir.join("bin").join("mw-remember")).unwrap();
    dir
}

fn install_hooks(home: &Path) {
    let out = Command::new(env!("CARGO_BIN_EXE_mw"))
        .args(["hooks", "install"])
        .env("HOME", home)
        .env("SHELL", "/bin/bash")
        .env("MEMORYWHALE_DATA_DIR", home.join("data"))
        .output()
        .unwrap();
    assert!(out.status.success(), "install failed: {out:?}");
}

/// Run one command in an interactive bash with the sandbox rc loaded.
fn run_bash(home: &Path, cwd: &Path, script: &str, extra: &[(&str, &str)]) {
    let mut cmd = Command::new("bash");
    cmd.arg("-i")
        .current_dir(cwd)
        .env("HOME", home)
        .env("MEMORYWHALE_DATA_DIR", home.join("data"))
        .env(
            "PATH",
            format!(
                "{}:{}",
                home.join("bin").display(),
                std::env::var("PATH").unwrap()
            ),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (k, v) in extra {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().unwrap();
    {
        use std::io::Write;
        // Trailing `true` gives the prompt hook a chance to fire for `script`.
        write!(child.stdin.as_mut().unwrap(), "{script}\ntrue\nexit\n").unwrap();
    }
    child.wait().unwrap();
}

fn hook_rows(home: &Path) -> Vec<(String, String, i64)> {
    let db = home.join("data").join("memorywhale.sqlite3");
    if !db.exists() {
        return Vec::new();
    }
    let conn = rusqlite::Connection::open(db).unwrap();
    let exists: bool = conn
        .prepare("SELECT 1 FROM pragma_table_info('command_runs') WHERE name='capture_kind'")
        .and_then(|mut s| s.exists([]))
        .unwrap_or(false);
    if !exists {
        return Vec::new();
    }
    let mut stmt = conn
        .prepare("SELECT command, cwd, exit_code FROM command_runs WHERE capture_kind = 'hook'")
        .unwrap();
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                r.get::<_, Option<i64>>(2)?.unwrap_or(-1),
            ))
        })
        .unwrap()
        .flatten()
        .collect();
    rows
}

/// The hook writes from a detached subshell, so rows land asynchronously.
/// Poll rather than guess a sleep.
fn wait_for_hook_row(home: &Path, command: &str) -> Option<(String, String, i64)> {
    for _ in 0..60 {
        if let Some(row) = hook_rows(home).into_iter().find(|(c, _, _)| c == command) {
            return Some(row);
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    None
}

/// Negative assertions have nothing to poll for: wait out the async write.
fn settle() {
    std::thread::sleep(std::time::Duration::from_secs(3));
}

// The live tests drive a real interactive bash and `sh`, so they are Unix-only.
#[cfg(unix)]
#[test]
fn hook_records_command_cwd_and_exit_code() {
    let home = sandbox("basic");
    install_hooks(&home);

    let rc = fs::read_to_string(home.join(".bashrc")).unwrap();
    assert!(
        rc.contains("memorywhale shell hooks"),
        "rc block missing: {rc}"
    );
    // Idempotent: installing twice must not duplicate the block.
    install_hooks(&home);
    let rc2 = fs::read_to_string(home.join(".bashrc")).unwrap();
    assert_eq!(rc2.matches(">>> memorywhale shell hooks >>>").count(), 1);

    let work = home.join("work");
    run_bash(&home, &work, "sh -c 'exit 7'", &[]);

    let hit = wait_for_hook_row(&home, "sh")
        .unwrap_or_else(|| panic!("no hook row for `sh`; got {:?}", hook_rows(&home)));
    let rows = hook_rows(&home);
    assert_eq!(hit.2, 7, "wrong exit code in {rows:?}");
    assert!(
        Path::new(&hit.1).ends_with("work"),
        "wrong cwd {:?} in {rows:?}",
        hit.1
    );
    let conn = rusqlite::Connection::open(home.join("data/memorywhale.sqlite3")).unwrap();
    let agent: Option<String> = conn
        .query_row(
            "SELECT agent FROM command_runs WHERE command = ?1",
            [&hit.0],
            |row| row.get(0),
        )
        .unwrap();
    assert!(
        agent.is_none(),
        "normal terminal hook rows stay unattributed"
    );
}

#[cfg(unix)]
#[test]
fn wrapper_session_suppresses_hook_rows() {
    let home = sandbox("guard");
    install_hooks(&home);
    run_bash(
        &home,
        &home.join("work"),
        "sh -c 'exit 7'",
        &[("MW_RECORDING", "1")],
    );
    settle();
    assert!(
        hook_rows(&home).is_empty(),
        "hook logged inside an mw capture session: {:?}",
        hook_rows(&home)
    );
}

/// Run `mw hooks <sub> pwsh` against a sandbox HOME. Returns command output.
fn mw_hooks_pwsh(home: &Path, sub: &str) -> std::process::Output {
    mw_hooks_shell(home, sub, "pwsh")
}

fn mw_hooks_shell(home: &Path, sub: &str, shell: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_mw"))
        .args(["hooks", sub, shell])
        .current_dir(home)
        .env("HOME", home)
        // $SHELL is bash here — proves the explicit `pwsh` arg is what selects
        // PowerShell, independent of $SHELL detection.
        .env("SHELL", "/bin/bash")
        .env("MEMORYWHALE_DATA_DIR", "data")
        .output()
        .unwrap()
}

/// PowerShell install/uninstall is pure file editing — no real pwsh needed.
/// (A live `pwsh -i` capture test is a follow-up; no PowerShell on CI/Unix.)
#[test]
fn powershell_hook_block_install_is_idempotent() {
    let home = sandbox("pwsh");
    // On Unix the profile lives under ~/.config/powershell; on Windows under
    // Documents\PowerShell (the sandbox HOME stands in for the real home).
    let profile = if cfg!(windows) {
        home.join("Documents").join("PowerShell")
    } else {
        home.join(".config").join("powershell")
    }
    .join("Microsoft.PowerShell_profile.ps1");
    let hook = Path::new("data").join("memorywhale.ps1");
    let expected_block = format!(
        "# >>> memorywhale shell hooks >>>\n\
         # Managed by `mw hooks` — edit above/below, not inside.\n\
         if (Test-Path \"{h}\") {{ . \"{h}\" }}\n\
         # <<< memorywhale shell hooks <<<\n",
        h = hook.display()
    );

    assert!(mw_hooks_pwsh(&home, "install").status.success());
    let after_install = fs::read_to_string(&profile).unwrap();
    assert!(
        after_install.contains(&expected_block),
        "profile missing exact managed block.\n--- got ---\n{after_install}\n--- want ---\n{expected_block}"
    );
    // The dot-sourced hook script itself was generated.
    assert!(home.join(&hook).exists(), "hook script not written");

    // Idempotent: installing twice must not duplicate the block.
    assert!(mw_hooks_pwsh(&home, "install").status.success());
    let after_twice = fs::read_to_string(&profile).unwrap();
    assert_eq!(
        after_twice
            .matches(">>> memorywhale shell hooks >>>")
            .count(),
        1,
        "block duplicated on second install"
    );

    // Uninstall removes exactly the block.
    assert!(mw_hooks_pwsh(&home, "uninstall").status.success());
    let after_uninstall = fs::read_to_string(&profile).unwrap();
    assert!(
        !after_uninstall.contains("memorywhale shell hooks"),
        "block not removed: {after_uninstall}"
    );
    assert!(
        !home.join(&hook).exists(),
        "hook script left behind after uninstall"
    );
}

/// The PowerShell 7 profile in a sandbox HOME.
fn pwsh_profile(home: &Path) -> PathBuf {
    if cfg!(windows) {
        home.join("Documents").join("PowerShell")
    } else {
        home.join(".config").join("powershell")
    }
    .join("Microsoft.PowerShell_profile.ps1")
}

fn utf16le(text: &str) -> Vec<u8> {
    [0xFF, 0xFE]
        .into_iter()
        .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
        .collect()
}

fn from_utf16le(bytes: &[u8]) -> String {
    let body = bytes
        .strip_prefix(&[0xFF, 0xFE])
        .expect("profile lost its UTF-16 byte order mark");
    let (pairs, rest) = body.as_chunks::<2>();
    assert!(rest.is_empty(), "odd number of UTF-16 bytes");
    let units: Vec<u16> = pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
    String::from_utf16(&units).unwrap()
}

/// Windows PowerShell 5.1 writes `>`, `>>` and `Out-File` in UTF-16 LE, so a
/// profile made with `"..." >> $PROFILE` is in it. Installing the hook must
/// keep what the profile already held, in the same encoding.
#[test]
fn powershell_hook_keeps_a_utf16_profile() {
    let home = sandbox("pwsh-utf16");
    let profile = pwsh_profile(&home);
    fs::create_dir_all(profile.parent().unwrap()).unwrap();
    let own = "# café 🐋\r\nSet-Alias ll Get-ChildItem\r\nImport-Module posh-git\r\n";
    fs::write(&profile, utf16le(own)).unwrap();

    assert!(mw_hooks_pwsh(&home, "install").status.success());
    let installed = from_utf16le(&fs::read(&profile).unwrap());
    assert!(installed.starts_with(own), "profile changed: {installed}");
    assert!(
        installed.contains("# >>> memorywhale shell hooks >>>"),
        "{installed}"
    );
    let status = mw_hooks_pwsh(&home, "status");
    let status = String::from_utf8_lossy(&status.stdout);
    assert!(status.contains("powershell hook: installed"), "{status}");

    assert!(mw_hooks_pwsh(&home, "uninstall").status.success());
    assert_eq!(fs::read(&profile).unwrap(), utf16le(own));
}

#[test]
fn uninstall_leaves_an_unwired_utf16_profile_unchanged() {
    let home = sandbox("pwsh-unwired");
    let profile = pwsh_profile(&home);
    fs::create_dir_all(profile.parent().unwrap()).unwrap();
    let own = utf16le("Set-Alias ll Get-ChildItem\r\nImport-Module posh-git");
    fs::write(&profile, &own).unwrap();

    assert!(mw_hooks_pwsh(&home, "uninstall").status.success());
    assert_eq!(fs::read(&profile).unwrap(), own);
}

#[test]
fn hook_install_leaves_a_profile_it_cannot_read_unchanged() {
    let home = sandbox("pwsh-unsupported");
    let profile = pwsh_profile(&home);
    fs::create_dir_all(profile.parent().unwrap()).unwrap();
    let profiles: &[(&str, &[u8])] = &[
        (
            "Windows-1252",
            b"# caf\xe9\r\nSet-Alias ll Get-ChildItem\r\n",
        ),
        ("UTF-32 LE", b"\xff\xfe\0\0#\0\0\0x\0\0\0"),
        ("UTF-16 LE without BOM", b"#\0x\0"),
    ];
    for &(encoding, own) in profiles {
        fs::write(&profile, own).unwrap();
        let out = mw_hooks_pwsh(&home, "install");
        assert!(!out.status.success(), "{encoding}: {out:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("left it unchanged"), "{encoding}: {stderr}");
        assert_eq!(fs::read(&profile).unwrap(), own);

        assert!(mw_hooks_pwsh(&home, "uninstall").status.success());
        assert_eq!(fs::read(&profile).unwrap(), own);
    }
}

/// `powershell` is Windows PowerShell 5.1, which reads its own profile folder.
#[cfg(windows)]
#[test]
fn windows_powershell_uses_its_own_profile_folder() {
    let home = sandbox("winps");
    let documents = home.join("Documents");
    assert!(mw_hooks_shell(&home, "install", "powershell")
        .status
        .success());
    let profile = documents
        .join("WindowsPowerShell")
        .join("Microsoft.PowerShell_profile.ps1");
    assert!(fs::read_to_string(&profile)
        .unwrap()
        .contains("memorywhale shell hooks"));
    assert!(
        !documents.join("PowerShell").exists(),
        "pwsh profile touched"
    );
    assert!(mw_hooks_shell(&home, "uninstall", "powershell")
        .status
        .success());
    assert!(!fs::read_to_string(&profile)
        .unwrap()
        .contains("memorywhale shell hooks"));
}

#[cfg(unix)]
#[test]
fn off_gated_directory_records_nothing() {
    let home = sandbox("gate");
    install_hooks(&home);
    let work = home.join("work");
    fs::write(work.join(".mwignore"), "capture = \"off\"\n").unwrap();
    run_bash(&home, &work, "sh -c 'exit 7'", &[]);
    settle();
    assert!(
        hook_rows(&home).is_empty(),
        "hook wrote in an off-gated directory: {:?}",
        hook_rows(&home)
    );
}
