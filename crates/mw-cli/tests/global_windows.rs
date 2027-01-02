//! `mw global on|off|status` on native Windows wires always-on PowerShell
//! capture: the `mw hooks` block in the Windows PowerShell 5.1 profile, and in
//! the PowerShell 7 profile when `pwsh` is on PATH.
//!
//! Every run points HOME at a sandbox (so the profiles land in
//! `<sandbox>\Documents`) and PATH at a sandbox folder that either holds a
//! stand-in `pwsh.exe` or nothing, so detection is decided by the test.
#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BEGIN: &str = "# >>> memorywhale shell hooks >>>";

fn sandbox(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-global-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("data")).unwrap();
    fs::create_dir_all(dir.join("path")).unwrap();
    fs::create_dir_all(dir.join("work")).unwrap();
    dir
}

/// Put a stand-in `pwsh.exe` on the sandbox PATH; detection only looks for it.
fn install_fake_pwsh(home: &Path) {
    fs::write(home.join("path").join("pwsh.exe"), b"").unwrap();
}

fn mw_global(home: &Path, sub: &str) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_mw"))
        .args(["global", sub])
        .current_dir(home.join("work"))
        .env("HOME", home)
        .env("PATH", home.join("path"))
        .env("MEMORYWHALE_DATA_DIR", home.join("data"))
        .env_remove("SHELL")
        .output()
        .unwrap();
    assert!(out.status.success(), "mw global {sub} failed: {out:?}");
    out
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn windows_powershell_profile(home: &Path) -> PathBuf {
    home.join("Documents")
        .join("WindowsPowerShell")
        .join("Microsoft.PowerShell_profile.ps1")
}

fn powershell7_profile(home: &Path) -> PathBuf {
    home.join("Documents")
        .join("PowerShell")
        .join("Microsoft.PowerShell_profile.ps1")
}

fn hook_script(home: &Path) -> PathBuf {
    home.join("data").join("memorywhale.ps1")
}

fn expected_block(home: &Path) -> String {
    format!(
        "{BEGIN}\n\
         # Managed by `mw hooks` — edit above/below, not inside.\n\
         if (Test-Path \"{h}\") {{ . \"{h}\" }}\n\
         # <<< memorywhale shell hooks <<<\n",
        h = hook_script(home).display()
    )
}

#[test]
fn on_wires_windows_powershell_only_without_pwsh() {
    let home = sandbox("on-no-pwsh");
    let out = stdout(&mw_global(&home, "on"));

    let profile = fs::read_to_string(windows_powershell_profile(&home)).unwrap();
    assert!(
        profile.contains(&expected_block(&home)),
        "Windows PowerShell profile missing the managed block:\n{profile}"
    );
    assert!(hook_script(&home).exists(), "hook script not written");
    assert!(
        !powershell7_profile(&home).exists(),
        "PowerShell 7 profile written although pwsh is not on PATH"
    );
    assert!(out.contains("pwsh` not found on PATH"), "{out}");
    // Nothing of the Unix session wiring.
    assert!(!home.join(".bashrc").exists(), ".bashrc touched");
    assert!(!home.join("data").join("global-hook.sh").exists());
}

#[test]
fn on_also_wires_powershell7_when_pwsh_is_on_path() {
    let home = sandbox("on-pwsh");
    install_fake_pwsh(&home);
    mw_global(&home, "on");

    for profile in [
        windows_powershell_profile(&home),
        powershell7_profile(&home),
    ] {
        let text = fs::read_to_string(&profile).unwrap();
        assert!(
            text.contains(&expected_block(&home)),
            "{} missing the managed block:\n{text}",
            profile.display()
        );
    }
}

#[test]
fn on_is_idempotent() {
    let home = sandbox("idempotent");
    install_fake_pwsh(&home);
    mw_global(&home, "on");
    let first = (
        fs::read_to_string(windows_powershell_profile(&home)).unwrap(),
        fs::read_to_string(powershell7_profile(&home)).unwrap(),
    );
    let out = stdout(&mw_global(&home, "on"));
    let second = (
        fs::read_to_string(windows_powershell_profile(&home)).unwrap(),
        fs::read_to_string(powershell7_profile(&home)).unwrap(),
    );
    assert_eq!(first, second, "second `on` changed the profiles");
    assert_eq!(second.0.matches(BEGIN).count(), 1);
    assert_eq!(second.1.matches(BEGIN).count(), 1);
    assert!(out.contains("(already wired)"), "{out}");
}

#[test]
fn off_removes_only_the_managed_block() {
    let home = sandbox("off");
    install_fake_pwsh(&home);
    let before = "Set-Alias ll Get-ChildItem\r\n$env:EDITOR = 'code'\r\n";
    let after = "# my own line after\n";
    for profile in [
        windows_powershell_profile(&home),
        powershell7_profile(&home),
    ] {
        fs::create_dir_all(profile.parent().unwrap()).unwrap();
        fs::write(&profile, before).unwrap();
    }
    mw_global(&home, "on");
    // Text the user adds below the block must survive too.
    for profile in [
        windows_powershell_profile(&home),
        powershell7_profile(&home),
    ] {
        let mut text = fs::read_to_string(&profile).unwrap();
        text.push_str(after);
        fs::write(&profile, text).unwrap();
    }

    let out = stdout(&mw_global(&home, "off"));
    for profile in [
        windows_powershell_profile(&home),
        powershell7_profile(&home),
    ] {
        let text = fs::read_to_string(&profile).unwrap();
        assert!(!text.contains("memorywhale shell hooks"), "{text}");
        assert!(text.contains("Set-Alias ll Get-ChildItem"), "{text}");
        assert!(text.contains("$env:EDITOR = 'code'"), "{text}");
        assert!(text.contains(after.trim_end()), "{text}");
    }
    assert!(!hook_script(&home).exists(), "hook script left behind");
    assert!(out.contains("DISABLED"), "{out}");

    // A second `off` finds nothing and changes nothing.
    let snapshot = fs::read_to_string(windows_powershell_profile(&home)).unwrap();
    let out = stdout(&mw_global(&home, "off"));
    assert!(out.contains("nothing to remove"), "{out}");
    assert_eq!(
        fs::read_to_string(windows_powershell_profile(&home)).unwrap(),
        snapshot
    );
}

#[test]
fn off_does_not_create_missing_profiles() {
    let home = sandbox("off-empty");
    mw_global(&home, "off");
    assert!(!windows_powershell_profile(&home).exists());
    assert!(!powershell7_profile(&home).exists());
}

#[test]
fn status_reports_each_profile_and_the_hook_script() {
    let home = sandbox("status");
    let wps = windows_powershell_profile(&home);
    let ps7 = powershell7_profile(&home);

    let out = stdout(&mw_global(&home, "status"));
    assert!(out.contains("always-on PowerShell capture: OFF"), "{out}");
    assert!(
        out.contains(&format!(
            "Windows PowerShell 5.1 profile {}: not wired",
            wps.display()
        )),
        "{out}"
    );
    assert!(
        out.contains(&format!(
            "PowerShell 7 profile {}: not wired (pwsh not found on PATH)",
            ps7.display()
        )),
        "{out}"
    );
    assert!(out.contains("(not installed yet)"), "{out}");
    assert!(out.contains("run `mw global on`"), "{out}");
    assert!(!out.contains(".bashrc"), "{out}");
    assert!(out.contains("capture mode here"), "{out}");

    mw_global(&home, "on");
    let out = stdout(&mw_global(&home, "status"));
    assert!(out.contains("always-on PowerShell capture: ON"), "{out}");
    assert!(
        out.contains(&format!(
            "Windows PowerShell 5.1 profile {}: wired",
            wps.display()
        )),
        "{out}"
    );
    // println! writes a bare \n on Windows too.
    assert!(
        out.contains(&format!("hook script: {}\n", hook_script(&home).display())),
        "{out}"
    );
    assert!(!out.contains("run `mw global on`"), "{out}");

    // `mw status` is the same report.
    let plain = Command::new(env!("CARGO_BIN_EXE_mw"))
        .arg("status")
        .current_dir(home.join("work"))
        .env("HOME", &home)
        .env("PATH", home.join("path"))
        .env("MEMORYWHALE_DATA_DIR", home.join("data"))
        .output()
        .unwrap();
    assert!(stdout(&plain).contains("always-on PowerShell capture: ON"));

    // pwsh installed later: status shows PowerShell 7 unwired, without the note.
    install_fake_pwsh(&home);
    let out = stdout(&mw_global(&home, "status"));
    assert!(
        out.contains(&format!(
            "PowerShell 7 profile {}: not wired\n",
            ps7.display()
        )),
        "{out}"
    );
}

/// `mw global` and `mw hooks install powershell` write the same block, so each
/// undoes the other.
#[test]
fn global_and_hooks_share_the_block() {
    let home = sandbox("shared");
    let hooks = Command::new(env!("CARGO_BIN_EXE_mw"))
        .args(["hooks", "install", "powershell"])
        .env("HOME", &home)
        .env("PATH", home.join("path"))
        .env("MEMORYWHALE_DATA_DIR", home.join("data"))
        .output()
        .unwrap();
    assert!(hooks.status.success(), "{hooks:?}");
    let via_hooks = fs::read_to_string(windows_powershell_profile(&home)).unwrap();

    let out = stdout(&mw_global(&home, "status"));
    assert!(out.contains("always-on PowerShell capture: ON"), "{out}");
    mw_global(&home, "on");
    assert_eq!(
        fs::read_to_string(windows_powershell_profile(&home)).unwrap(),
        via_hooks
    );
    mw_global(&home, "off");
    assert!(!fs::read_to_string(windows_powershell_profile(&home))
        .unwrap()
        .contains(BEGIN));
}

/// Windows PowerShell 5.1 reads a profile without a byte order mark in the
/// ANSI code page. With the data folder under a user name such as `José`, the
/// hook path in the profile must still name the real file there.
#[test]
fn windows_powershell_loads_the_hook_from_a_non_ascii_folder() {
    let home = sandbox("non-ascii");
    let data = home.join("donn\u{e9}es Jos\u{e9}");
    let out = Command::new(env!("CARGO_BIN_EXE_mw"))
        .args(["global", "on"])
        .current_dir(home.join("work"))
        .env("HOME", &home)
        .env("PATH", home.join("path"))
        .env("MEMORYWHALE_DATA_DIR", &data)
        .env_remove("SHELL")
        .output()
        .unwrap();
    assert!(out.status.success(), "mw global on failed: {out:?}");
    assert!(data.join("memorywhale.ps1").is_file());

    let profile = windows_powershell_profile(&home);
    let check = format!(
        ". '{}'; if ($global:__MW_HOOK_LOADED) {{ 'hook loaded' }} else {{ 'hook not loaded' }}",
        profile.display()
    );
    let ps = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &check])
        .env("MW_HOOK_OFF", "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ps.stdout);
    assert!(
        said.contains("hook loaded") && !said.contains("not"),
        "{said}\n{ps:?}"
    );
}
