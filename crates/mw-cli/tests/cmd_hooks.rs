//! `mw hooks install|uninstall|status cmd`: the cmd.exe hook through Clink.
//!
//! Every test points the AutoRun key at a scratch key under
//! `HKCU\Software\MemoryWhaleTest\` (deleted afterwards) and Clink at a fake
//! `clink.cmd`, so the real cmd.exe setup is never touched. The live capture
//! test needs a real Clink: set `MW_TEST_CLINK` to its `clink_x64.exe`.
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[cfg(windows)]
use memorywhale_cli::cmd_hook::{registry, RawValue, AUTORUN_VALUE};

const TEST_ROOT: &str = r"Software\MemoryWhaleTest";

struct Sandbox {
    dir: PathBuf,
    key: String,
}

impl Sandbox {
    fn new(name: &str) -> Self {
        let mut random = [0u8; 4];
        getrandom::fill(&mut random).unwrap();
        let tag = format!(
            "{name}-{}-{}",
            std::process::id(),
            random
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
        let dir = std::env::temp_dir().join(format!("mw-cmd-hooks-{tag}"));
        let _ = fs::remove_dir_all(&dir);
        for sub in ["data", "home", "fake", "bin", "work"] {
            fs::create_dir_all(dir.join(sub)).unwrap();
        }
        // A stand-in for Clink that only logs how it was called.
        fs::write(
            dir.join("fake").join("clink.cmd"),
            "@echo %*>>\"%~dp0calls.log\"\r\n",
        )
        .unwrap();
        Sandbox {
            dir,
            key: format!(r"{TEST_ROOT}\{tag}"),
        }
    }

    fn data(&self) -> PathBuf {
        self.dir.join("data")
    }

    fn mw(&self, args: &[&str], clink: Option<&Path>) -> Output {
        let fake = self.dir.join("fake").join("clink.cmd");
        Command::new(env!("CARGO_BIN_EXE_mw"))
            .args(args)
            .env("HOME", self.dir.join("home"))
            .env("MEMORYWHALE_DATA_DIR", self.data())
            .env("MW_CMD_AUTORUN_KEY", &self.key)
            .env("MW_CLINK", clink.unwrap_or(&fake))
            .output()
            .unwrap()
    }

    /// The fake clink's logged arguments, without quotes: Rust quotes a `.cmd`
    /// argument holding characters such as the `~` in a short temp path
    /// (`C:\Users\RUNNER~1\...` on CI), and real Clink receives the same path.
    fn calls(&self) -> String {
        fs::read_to_string(self.dir.join("fake").join("calls.log"))
            .unwrap_or_default()
            .replace('"', "")
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = Command::new("reg")
            .args(["delete", &format!(r"HKCU\{}", self.key), "/f"])
            .output();
        // Drop the shared parent too, unless another test still has a key in it.
        #[cfg(windows)]
        let _ = registry::delete_empty_key(TEST_ROOT);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn ok(out: &Output) -> String {
    assert!(
        out.status.success(),
        "mw failed: {}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[cfg(windows)]
fn autorun(sb: &Sandbox) -> Option<RawValue> {
    registry::read(registry::Hive::CurrentUser, &sb.key, AUTORUN_VALUE).unwrap()
}

#[cfg(windows)]
#[test]
fn install_chains_existing_autorun_and_uninstall_restores_it_exactly() {
    let sb = Sandbox::new("chain");
    // REG_EXPAND_SZ with an unexpanded variable: both must survive verbatim.
    let original = RawValue::from_text(2, r"doskey /macrofile=%USERPROFILE%\macros.txt");
    registry::write(&sb.key, AUTORUN_VALUE, &original).unwrap();

    let first = ok(&sb.mw(&["hooks", "install", "cmd"], None));
    assert!(first.contains("INSTALLED (cmd"), "{first}");
    let after_one = autorun(&sb).unwrap();
    ok(&sb.mw(&["hooks", "install", "cmd"], None));
    let after_two = autorun(&sb).unwrap();
    assert_eq!(
        after_one, after_two,
        "a second install must not chain again"
    );
    assert_eq!(after_two.kind, 2, "value type is kept");
    let text = after_two.text();
    let fake = sb.dir.join("fake").join("clink.cmd");
    assert_eq!(
        text,
        format!(
            "\"{}\" inject --autorun --quiet & doskey /macrofile=%USERPROFILE%\\macros.txt",
            fake.display()
        )
    );
    let script = sb.data().join("clink").join("memorywhale.lua");
    let lua = fs::read_to_string(&script).unwrap();
    assert!(lua.contains("--command-from-env MW_HOOK_COMMAND_LINE"));
    assert!(lua.contains("MW_HOOK_OFF") && lua.contains("MW_RECORDING"));
    let dir = sb.data().join("clink");
    assert!(sb
        .calls()
        .contains(&format!("installscripts {}", dir.display())));

    let status = ok(&sb.mw(&["hooks", "status", "cmd"], None));
    assert!(status.contains("cmd hook: installed"), "{status}");
    assert!(status.contains("managed by mw"), "{status}");

    let removed = ok(&sb.mw(&["hooks", "uninstall", "cmd"], None));
    assert!(
        removed.contains("restored to its previous value"),
        "{removed}"
    );
    assert_eq!(
        autorun(&sb),
        Some(original),
        "exact bytes and type restored"
    );
    assert!(!script.exists());
    assert!(sb
        .calls()
        .contains(&format!("uninstallscripts {}", dir.display())));

    let again = ok(&sb.mw(&["hooks", "uninstall", "cmd"], None));
    assert!(again.contains("nothing to do"), "{again}");
    let status = ok(&sb.mw(&["hooks", "status", "cmd"], None));
    assert!(status.contains("cmd hook: not installed"), "{status}");
}

#[cfg(windows)]
#[test]
fn uninstall_deletes_an_autorun_value_that_did_not_exist() {
    let sb = Sandbox::new("fresh");
    ok(&sb.mw(&["hooks", "install", "cmd"], None));
    let text = autorun(&sb).unwrap().text();
    assert!(text.ends_with("inject --autorun --quiet"), "{text}");
    ok(&sb.mw(&["hooks", "uninstall", "cmd"], None));
    assert_eq!(autorun(&sb), None);
}

#[cfg(windows)]
#[test]
fn uninstall_keeps_edits_made_after_install() {
    let sb = Sandbox::new("edited");
    registry::write(
        &sb.key,
        AUTORUN_VALUE,
        &RawValue::from_text(1, "echo theirs"),
    )
    .unwrap();
    ok(&sb.mw(&["hooks", "install", "cmd"], None));
    let ours = autorun(&sb).unwrap().text();
    registry::write(
        &sb.key,
        AUTORUN_VALUE,
        &RawValue::from_text(1, &format!("{ours} & echo added later")),
    )
    .unwrap();
    let out = ok(&sb.mw(&["hooks", "uninstall", "cmd"], None));
    assert!(out.contains("removed only the mw entry"), "{out}");
    assert_eq!(
        autorun(&sb).unwrap().text(),
        "echo theirs & echo added later"
    );
}

#[cfg(windows)]
#[test]
fn existing_clink_autorun_is_left_alone() {
    let sb = Sandbox::new("clinkrun");
    let theirs = RawValue::from_text(1, r#""C:\Tools\clink\clink.bat" inject --autorun"#);
    registry::write(&sb.key, AUTORUN_VALUE, &theirs).unwrap();
    let out = ok(&sb.mw(&["hooks", "install", "cmd"], None));
    assert!(out.contains("Clink already starts with cmd.exe"), "{out}");
    assert_eq!(autorun(&sb), Some(theirs.clone()));
    ok(&sb.mw(&["hooks", "uninstall", "cmd"], None));
    assert_eq!(autorun(&sb), Some(theirs));
}

#[cfg(windows)]
#[test]
fn install_without_clink_explains_and_changes_nothing() {
    let sb = Sandbox::new("noclink");
    let missing = sb.dir.join("no-such-clink.exe");
    let out = sb.mw(&["hooks", "install", "cmd"], Some(&missing));
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("needs Clink"), "{err}");
    assert!(err.contains("winget install chrisant996.Clink"), "{err}");
    assert!(err.contains("mw-run <command>"), "{err}");
    assert_eq!(autorun(&sb), None);
    assert!(!sb.data().join("clink").exists());
}

#[cfg(not(windows))]
#[test]
fn cmd_hooks_are_windows_only() {
    let sb = Sandbox::new("unix");
    let out = sb.mw(&["hooks", "install", "cmd"], None);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("only on Windows"));
}

fn hook_rows(data: &Path) -> Vec<(String, String, i64)> {
    let db = data.join("memorywhale.sqlite3");
    if !db.exists() {
        return Vec::new();
    }
    let conn = rusqlite::Connection::open(db).unwrap();
    let Ok(mut stmt) = conn.prepare(
        "SELECT command, cwd, exit_code FROM command_runs WHERE capture_kind = 'hook' ORDER BY id",
    ) else {
        return Vec::new();
    };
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

/// Run `lines` in an interactive cmd.exe with real Clink and the installed
/// hook. Clink only hooks a real console, so cmd gets its own (minimized)
/// console through `start`, and a driver script feeds it the lines.
#[cfg(windows)]
fn run_cmd_with_clink(sb: &Sandbox, clink: &Path, lines: &[&str], extra: &[(&str, &str)]) {
    use std::os::windows::process::CommandExt;
    let driver = sb.dir.join("driver");
    fs::create_dir_all(&driver).unwrap();
    let queue: String = lines
        .iter()
        .chain(std::iter::once(&"exit"))
        .map(|line| format!("  [==[{line}]==],\n"))
        .collect();
    fs::write(
        driver.join("driver.lua"),
        format!(
            "local queue = {{\n{queue}}}\nlocal i = 0\n\
             clink.onprovideline(function() i = i + 1; return queue[i] end)\n"
        ),
    )
    .unwrap();
    let profile = sb.dir.join("clink-profile");
    fs::create_dir_all(&profile).unwrap();
    let inner = format!(
        "\"\"{}\" inject --quiet --nolog --profile \"{}\" --scripts \"{}\"\"",
        clink.display(),
        profile.display(),
        sb.data().join("clink").display()
    );
    let path = format!(
        "{};{}",
        sb.dir.join("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut cmd = Command::new("cmd.exe");
    cmd.raw_arg(format!(
        "/d /c start \"mw-cmd-hook-test\" /min /wait cmd.exe /d /k {inner}"
    ))
    .current_dir(sb.dir.join("work"))
    .env("HOME", sb.dir.join("home"))
    .env("MEMORYWHALE_DATA_DIR", sb.data())
    .env("CLINK_PATH", &driver)
    .env("PATH", path)
    .env_remove("MW_HOOK_OFF")
    .env_remove("MW_RECORDING");
    for (k, v) in extra {
        cmd.env(k, v);
    }
    let status = cmd.status().unwrap();
    assert!(status.success(), "cmd.exe run failed: {status:?}");
}

#[cfg(windows)]
fn wait_for_rows(data: &Path, count: usize) -> Vec<(String, String, i64)> {
    for _ in 0..60 {
        let rows = hook_rows(data);
        if rows.len() >= count {
            return rows;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    hook_rows(data)
}

#[cfg(windows)]
#[test]
fn clink_hook_records_command_exit_code_and_cwd() {
    let Some(clink) = std::env::var_os("MW_TEST_CLINK").map(PathBuf::from) else {
        eprintln!("skipped: set MW_TEST_CLINK to a clink_x64.exe to run the live cmd.exe test");
        return;
    };
    let sb = Sandbox::new("live");
    fs::copy(
        env!("CARGO_BIN_EXE_mw-remember"),
        sb.dir.join("bin").join("mw-remember.exe"),
    )
    .unwrap();
    fs::create_dir_all(sb.dir.join("work").join("sub dir")).unwrap();
    ok(&sb.mw(&["hooks", "install", "cmd"], None));

    let tricky = r#"echo "a&b" 50% ^| x & cmd /c exit 7"#;
    run_cmd_with_clink(
        &sb,
        &clink,
        &[
            tricky,
            r#"cd "sub dir""#,
            "cmd /c exit 3",
            "set MW_HOOK_OFF=1",
            "cmd /c exit 9",
        ],
        &[],
    );
    let rows = wait_for_rows(&sb.data(), 3);
    let work = sb.dir.join("work");
    let sub = work.join("sub dir");
    let mut expected = vec![
        (tricky.to_string(), work.display().to_string(), 7),
        (r#"cd "sub dir""#.to_string(), sub.display().to_string(), 0),
        ("cmd /c exit 3".to_string(), sub.display().to_string(), 3),
    ];
    expected.sort();
    // Each line is stored by its own background mw-remember, so rows can
    // land in any order; compare them sorted.
    let sorted = |mut rows: Vec<(String, String, i64)>| {
        rows.sort();
        rows
    };
    // MW_HOOK_OFF stops both the line that set it and the line after it.
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert_eq!(
        sorted(hook_rows(&sb.data())),
        expected,
        "first rows: {rows:?}"
    );

    // Inside a full `mw` recording the hook stays quiet.
    run_cmd_with_clink(&sb, &clink, &["cmd /c exit 4"], &[("MW_RECORDING", "1")]);
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!(sorted(hook_rows(&sb.data())), expected);

    ok(&sb.mw(&["hooks", "uninstall", "cmd"], None));
}
