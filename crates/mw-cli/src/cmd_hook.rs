//! `mw hooks install|uninstall|status cmd`: command capture for cmd.exe.
//!
//! cmd.exe has no prompt callback. `PROMPT` is a fixed format string (its `$`
//! codes cannot run anything) and doskey macros only fire for the words they
//! define, so neither sees every command. Clink, which replaces cmd's line
//! editor, does: its Lua `onendedit` event gets each entered line and
//! `onbeginedit` runs before the next prompt with `%ERRORLEVEL%` available.
//! So the hook is a Clink script, and this module needs Clink.
//!
//! Install does three things, each undone by uninstall:
//! 1. writes `memorywhale.lua` into `<data dir>\clink\`;
//! 2. registers that folder with `clink installscripts` (Clink's own per-user
//!    mechanism, so it works however Clink is started);
//! 3. if Clink does not already start with every cmd.exe, adds a managed
//!    `clink inject --autorun` entry to `HKCU\...\Command Processor\AutoRun`,
//!    in front of any value already there. The previous value (type and
//!    bytes) is saved and put back exactly on uninstall. HKLM is only read.
//!
//! `MW_CMD_AUTORUN_KEY` replaces the AutoRun key path (relative to HKCU) and
//! `MW_CLINK` names the Clink program; tests use both so they never touch the
//! real cmd.exe setup.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The real cmd.exe AutoRun key, relative to HKEY_CURRENT_USER.
pub const DEFAULT_AUTORUN_KEY: &str = r"Software\Microsoft\Command Processor";
/// The value cmd.exe runs at startup.
pub const AUTORUN_VALUE: &str = "AutoRun";
/// Environment variable carrying the command line from the Lua hook to
/// `mw-remember --command-from-env`.
pub const COMMAND_ENV: &str = "MW_HOOK_COMMAND_LINE";

const HOOK_LUA: &str = include_str!("../shell/memorywhale.lua");
const STATE_FILE: &str = "cmd-hook-autorun.json";
const REG_SZ: u32 = 1;

/// Shown when Clink cannot be found.
pub fn missing_clink_message() -> String {
    "cmd.exe capture needs Clink, and it was not found.\n\
     \n\
     cmd.exe has no per-command hook of its own: PROMPT is a fixed format string and\n\
     doskey macros only fire for the words they define, so neither sees every command.\n\
     Clink (https://chrisant996.github.io/clink/) adds that hook to cmd.exe.\n\
     \n\
     \x20 Install it:  winget install chrisant996.Clink\n\
     \x20 Then run:    mw hooks install cmd\n\
     \x20 Clink somewhere else? Set MW_CLINK to its clink.bat or clink_x64.exe.\n\
     \n\
     Without Clink, record single commands in cmd.exe with `mw-run <command>`."
        .to_string()
}

/// Where Clink lives: `autorun` is what cmd.exe should start (clink.bat picks
/// the right architecture), `runner` is what we run for `installscripts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clink {
    pub autorun: PathBuf,
    pub runner: PathBuf,
}

fn arch_exe() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "clink_arm64.exe"
    } else if cfg!(target_arch = "x86") {
        "clink_x86.exe"
    } else {
        "clink_x64.exe"
    }
}

/// Clink in `dir`, if it is there.
fn clink_in(dir: &Path) -> Option<Clink> {
    let bat = dir.join("clink.bat");
    let exe = [
        arch_exe(),
        "clink_x64.exe",
        "clink_x86.exe",
        "clink_arm64.exe",
    ]
    .iter()
    .map(|name| dir.join(name))
    .find(|path| path.is_file());
    match (bat.is_file(), exe) {
        (true, Some(exe)) => Some(Clink {
            autorun: bat,
            runner: exe,
        }),
        (true, None) => Some(Clink {
            autorun: bat.clone(),
            runner: bat,
        }),
        (false, Some(exe)) => Some(Clink {
            autorun: exe.clone(),
            runner: exe,
        }),
        (false, None) => None,
    }
}

/// Find Clink: `MW_CLINK`, then PATH, then the usual install folders.
pub fn find_clink() -> Option<Clink> {
    if let Some(path) = std::env::var_os("MW_CLINK").filter(|v| !v.is_empty()) {
        let path = PathBuf::from(path);
        if path.is_dir() {
            return clink_in(&path);
        }
        return path.is_file().then(|| Clink {
            autorun: path.clone(),
            runner: path,
        });
    }
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    for (var, tail) in [
        ("ProgramFiles(x86)", "clink"),
        ("ProgramFiles", "clink"),
        ("LOCALAPPDATA", r"Programs\clink"),
        ("USERPROFILE", r"scoop\apps\clink\current"),
    ] {
        if let Some(base) = std::env::var_os(var) {
            dirs.push(PathBuf::from(base).join(tail));
        }
    }
    dirs.iter().find_map(|dir| clink_in(dir))
}

/// The AutoRun key, relative to HKCU. `MW_CMD_AUTORUN_KEY` overrides it.
pub fn autorun_key() -> Result<String, String> {
    match std::env::var("MW_CMD_AUTORUN_KEY") {
        Ok(key) if !key.trim().is_empty() => {
            let key = key.trim().trim_matches('\\').to_string();
            if key.to_ascii_uppercase().starts_with("HKEY")
                || key.to_ascii_uppercase().starts_with("HKLM")
            {
                return Err(
                    "MW_CMD_AUTORUN_KEY is a path under HKEY_CURRENT_USER, without the hive"
                        .to_string(),
                );
            }
            Ok(key)
        }
        _ => Ok(DEFAULT_AUTORUN_KEY.to_string()),
    }
}

fn key_overridden() -> bool {
    std::env::var("MW_CMD_AUTORUN_KEY").is_ok_and(|k| !k.trim().is_empty())
}

/// The AutoRun command that starts Clink.
pub fn autorun_segment(clink: &Clink) -> String {
    format!("\"{}\" inject --autorun --quiet", clink.autorun.display())
}

/// Put `segment` in front of an existing AutoRun command. Ours goes first so
/// a trailing `rem` (which swallows the rest of a line) or `exit` in the
/// user's value can't stop it; theirs still runs right after.
pub fn chain(previous: Option<&str>, segment: &str) -> String {
    match previous.map(str::trim) {
        Some(prev) if !prev.is_empty() => format!("{segment} & {prev}"),
        _ => segment.to_string(),
    }
}

/// Take `segment` back out of an AutoRun command that was edited after we
/// wrote it. `None` means nothing of ours is left in it.
pub fn unchain(current: &str, segment: &str) -> Option<String> {
    if current.trim() == segment {
        return Some(String::new());
    }
    for pattern in [format!("{segment} & "), format!(" & {segment}")] {
        if current.contains(&pattern) {
            return Some(current.replacen(&pattern, "", 1));
        }
    }
    current
        .contains(segment)
        .then(|| current.replacen(segment, "", 1).trim().to_string())
}

/// A registry value as stored: its type and raw bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawValue {
    pub kind: u32,
    pub data: Vec<u8>,
}

impl RawValue {
    pub fn from_text(kind: u32, text: &str) -> Self {
        let mut data = Vec::with_capacity(text.len() * 2 + 2);
        for unit in text.encode_utf16().chain(std::iter::once(0)) {
            data.extend_from_slice(&unit.to_le_bytes());
        }
        RawValue { kind, data }
    }

    /// The string, without its terminating NUL(s).
    pub fn text(&self) -> String {
        let units: Vec<u16> = self
            .data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
        String::from_utf16_lossy(&units[..end])
    }
}

/// What install changed, so uninstall can put it back exactly.
#[derive(Debug, Clone, PartialEq, Eq)]
struct State {
    key: String,
    segment: String,
    written: String,
    previous: Option<RawValue>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

impl State {
    fn to_json(&self) -> String {
        let previous = match &self.previous {
            Some(raw) => serde_json::json!({ "type": raw.kind, "data_hex": hex(&raw.data) }),
            None => serde_json::Value::Null,
        };
        serde_json::to_string_pretty(&serde_json::json!({
            "key": self.key,
            "segment": self.segment,
            "written": self.written,
            "previous": previous,
        }))
        .unwrap_or_default()
    }

    fn from_json(text: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        let previous = match value.get("previous") {
            Some(serde_json::Value::Null) | None => None,
            Some(prev) => Some(RawValue {
                kind: u32::try_from(prev.get("type")?.as_u64()?).ok()?,
                data: unhex(prev.get("data_hex")?.as_str()?)?,
            }),
        };
        Some(State {
            key: value.get("key")?.as_str()?.to_string(),
            segment: value.get("segment")?.as_str()?.to_string(),
            written: value.get("written")?.as_str()?.to_string(),
            previous,
        })
    }
}

fn hook_dir() -> Result<PathBuf, String> {
    Ok(crate::data_dir()?.join("clink"))
}

fn state_path() -> Result<PathBuf, String> {
    Ok(crate::data_dir()?.join(STATE_FILE))
}

fn read_state() -> Result<Option<State>, String> {
    match fs::read_to_string(state_path()?) {
        Ok(text) => Ok(State::from_json(&text)),
        Err(_) => Ok(None),
    }
}

/// The Lua hook, with the mw-remember that sits next to this `mw` as a
/// fallback for when mw-remember is not on PATH.
fn hook_script() -> String {
    let sibling = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("mw-remember.exe")))
        .filter(|path| path.is_file())
        .and_then(|path| path.to_str().map(ToOwned::to_owned))
        .filter(|path| !path.contains("]==]"));
    let line = match sibling {
        Some(path) => format!("local mw_installed_remember = [==[{path}]==]\n"),
        None => "local mw_installed_remember = nil\n".to_string(),
    };
    format!("{line}{HOOK_LUA}")
}

fn run_clink(clink: &Clink, args: &[&str]) -> Result<String, String> {
    let out = Command::new(&clink.runner)
        .args(args)
        .output()
        .map_err(|e| format!("failed to run {}: {e}", clink.runner.display()))?;
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    // `installscripts` / `uninstallscripts` exit 1 when there is nothing to
    // do ("is already installed" / "is not installed"); that is success here.
    let no_op = text.contains("already installed") || text.contains("is not installed");
    if out.status.success() || no_op {
        Ok(text)
    } else {
        Err(format!(
            "`clink {}` failed: {}{}",
            args.join(" "),
            text.trim(),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Does cmd.exe already start Clink without us (Clink's own autorun, or
/// someone else's)? Then we leave AutoRun alone.
fn clink_already_autoruns(current: Option<&str>, ours: Option<&str>) -> bool {
    let has_clink = |text: &str| {
        let text = match ours {
            Some(seg) => text.replace(seg, ""),
            None => text.to_string(),
        };
        text.to_ascii_lowercase().contains("clink")
    };
    if current.is_some_and(has_clink) {
        return true;
    }
    // A test key stands in for HKCU only; the machine-wide value is real.
    !key_overridden()
        && registry::read(
            registry::Hive::LocalMachine,
            DEFAULT_AUTORUN_KEY,
            AUTORUN_VALUE,
        )
        .ok()
        .flatten()
        .is_some_and(|raw| has_clink(&raw.text()))
}

pub fn install() -> Result<(), String> {
    if !cfg!(windows) {
        return Err(not_windows());
    }
    let clink = find_clink().ok_or_else(missing_clink_message)?;
    let dir = hook_dir()?;
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create {}: {e}", dir.display()))?;
    let script = dir.join("memorywhale.lua");
    fs::write(&script, hook_script())
        .map_err(|e| format!("failed to write {}: {e}", script.display()))?;
    let dir_str = dir
        .to_str()
        .ok_or_else(|| "data directory is not valid UTF-8".to_string())?;
    run_clink(&clink, &["installscripts", dir_str])?;

    let key = autorun_key()?;
    let autorun_note = install_autorun(&clink, &key)?;

    println!("mw: lightweight shell hooks INSTALLED (cmd, through Clink).");
    println!("  clink:   {}", clink.runner.display());
    println!("  hook:    {}", script.display());
    println!("  AutoRun: {autorun_note}");
    println!("  Records command, cwd, exit code and duration. No output — use `mw-run` for that.");
    println!("  Open a NEW cmd.exe window to start capturing. Turn off for one window: set MW_HOOK_OFF=1");
    Ok(())
}

fn install_autorun(clink: &Clink, key: &str) -> Result<String, String> {
    let shown = format!(r"HKCU\{key}\{AUTORUN_VALUE}");
    let current = registry::read(registry::Hive::CurrentUser, key, AUTORUN_VALUE)?;
    let current_text = current.as_ref().map(RawValue::text);
    let state = read_state()?;
    if let Some(state) = &state {
        if state.key == key
            && current_text
                .as_deref()
                .is_some_and(|t| t.contains(&state.segment))
        {
            return Ok(format!("{shown} already starts Clink (managed by mw)"));
        }
    }
    if clink_already_autoruns(current_text.as_deref(), None) {
        let _ = fs::remove_file(state_path()?);
        return Ok("Clink already starts with cmd.exe; left unchanged".to_string());
    }
    let segment = autorun_segment(clink);
    let written = chain(current_text.as_deref(), &segment);
    let kind = current.as_ref().map_or(REG_SZ, |raw| raw.kind);
    let new_state = State {
        key: key.to_string(),
        segment,
        written: written.clone(),
        previous: current,
    };
    // Save how to undo it before changing anything.
    let path = state_path()?;
    fs::write(&path, new_state.to_json())
        .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    registry::write(key, AUTORUN_VALUE, &RawValue::from_text(kind, &written))?;
    Ok(if new_state.previous.is_some() {
        format!("{shown} now starts Clink, then runs the previous command")
    } else {
        format!("{shown} set to start Clink")
    })
}

pub fn uninstall() -> Result<(), String> {
    if !cfg!(windows) {
        return Err(not_windows());
    }
    let autorun_note = uninstall_autorun()?;
    let dir = hook_dir()?;
    let had_script = dir.join("memorywhale.lua").is_file();
    let mut scripts_note = String::new();
    if let Some(clink) = find_clink() {
        if let Some(dir_str) = dir.to_str() {
            if let Err(err) = run_clink(&clink, &["uninstallscripts", dir_str]) {
                scripts_note = format!(" ({err})");
            }
        }
    } else if had_script {
        scripts_note = " (Clink not found, so its script path was left registered)".to_string();
    }
    let _ = fs::remove_file(dir.join("memorywhale.lua"));
    let _ = fs::remove_dir(&dir);
    if had_script || autorun_note.is_some() {
        println!("mw: shell hooks REMOVED (cmd).{scripts_note}");
        println!(
            "  AutoRun: {}",
            autorun_note.unwrap_or_else(|| "not changed by mw".to_string())
        );
    } else {
        println!("mw: no cmd.exe hook installed — nothing to do.");
    }
    Ok(())
}

/// Undo the AutoRun change. `None` when mw had not changed AutoRun.
fn uninstall_autorun() -> Result<Option<String>, String> {
    let Some(state) = read_state()? else {
        return Ok(None);
    };
    let shown = format!(r"HKCU\{}\{AUTORUN_VALUE}", state.key);
    let current = registry::read(registry::Hive::CurrentUser, &state.key, AUTORUN_VALUE)?;
    let note = match &current {
        Some(raw) if raw.text() == state.written => {
            match &state.previous {
                Some(prev) => registry::write(&state.key, AUTORUN_VALUE, prev)?,
                None => registry::delete(&state.key, AUTORUN_VALUE)?,
            }
            format!("{shown} restored to its previous value")
        }
        Some(raw) => match unchain(&raw.text(), &state.segment) {
            Some(rest) if rest.trim().is_empty() => {
                registry::delete(&state.key, AUTORUN_VALUE)?;
                format!("{shown} removed (it only held the mw entry)")
            }
            Some(rest) => {
                registry::write(
                    &state.key,
                    AUTORUN_VALUE,
                    &RawValue::from_text(raw.kind, &rest),
                )?;
                format!("{shown} edited since install; removed only the mw entry")
            }
            None => format!("{shown} no longer holds the mw entry; left unchanged"),
        },
        None => format!("{shown} already gone; left unchanged"),
    };
    let _ = fs::remove_file(state_path()?);
    Ok(Some(note))
}

pub fn status() -> Result<(), String> {
    if !cfg!(windows) {
        return Err(not_windows());
    }
    let script = hook_dir()?.join("memorywhale.lua");
    let clink = find_clink();
    let key = autorun_key()?;
    let current = registry::read(registry::Hive::CurrentUser, &key, AUTORUN_VALUE)?;
    let current_text = current.as_ref().map(RawValue::text);
    let state = read_state()?;
    let managed = state.as_ref().is_some_and(|s| {
        s.key == key
            && current_text
                .as_deref()
                .is_some_and(|text| text.contains(&s.segment))
    });
    let installed = script.is_file();
    println!(
        "cmd hook: {}",
        if installed {
            "installed"
        } else {
            "not installed"
        }
    );
    match &clink {
        Some(clink) => println!("  clink:   {}", clink.runner.display()),
        None => {
            println!("  clink:   not found (needed for cmd.exe capture; or use `mw-run <command>`)")
        }
    }
    println!(
        "  hook:    {}{}",
        script.display(),
        if installed { "" } else { " (missing)" }
    );
    if let (Some(clink), true) = (&clink, installed) {
        if let (Ok(list), Some(dir)) = (
            run_clink(clink, &["installscripts", "--list"]),
            script.parent().and_then(Path::to_str),
        ) {
            let registered = list
                .lines()
                .any(|line| line.trim().eq_ignore_ascii_case(dir));
            println!(
                "  scripts: {}",
                if registered {
                    "registered with Clink"
                } else {
                    "NOT registered with Clink; run `mw hooks install cmd` again"
                }
            );
        }
    }
    let autorun = if managed {
        "starts Clink (managed by mw)".to_string()
    } else if clink_already_autoruns(current_text.as_deref(), None) {
        "Clink already starts with cmd.exe".to_string()
    } else {
        "does not start Clink; cmd.exe windows will not be captured".to_string()
    };
    println!(r"  AutoRun: HKCU\{key}\{AUTORUN_VALUE} {autorun}");
    if let Some(text) = current_text {
        println!("           value: {text}");
    }
    Ok(())
}

fn not_windows() -> String {
    "cmd.exe exists only on Windows; use `mw hooks install` for bash, zsh or fish".to_string()
}

/// HKCU/HKLM string values through the Win32 registry API.
pub mod registry {
    use super::RawValue;

    #[derive(Clone, Copy, Debug)]
    pub enum Hive {
        CurrentUser,
        LocalMachine,
    }

    #[cfg(windows)]
    mod imp {
        use super::{Hive, RawValue};
        use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegDeleteValueW, RegOpenKeyExW,
            RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
            KEY_READ, KEY_WOW64_64KEY, KEY_WRITE, REG_OPTION_NON_VOLATILE,
        };

        fn wide(text: &str) -> Vec<u16> {
            text.encode_utf16().chain(std::iter::once(0)).collect()
        }

        struct Key(HKEY);
        impl Drop for Key {
            fn drop(&mut self) {
                // SAFETY: the handle came from a successful open/create.
                unsafe { RegCloseKey(self.0) };
            }
        }

        fn open(hive: Hive, key: &str, write: bool, create: bool) -> Result<Option<Key>, String> {
            let root = match hive {
                Hive::CurrentUser => HKEY_CURRENT_USER,
                Hive::LocalMachine => HKEY_LOCAL_MACHINE,
            };
            let access = (if write {
                KEY_WRITE | KEY_READ
            } else {
                KEY_READ
            }) | KEY_WOW64_64KEY;
            let name = wide(key);
            let mut handle: HKEY = std::ptr::null_mut();
            // SAFETY: valid NUL-terminated strings and out pointers.
            let status = unsafe {
                if create {
                    RegCreateKeyExW(
                        root,
                        name.as_ptr(),
                        0,
                        std::ptr::null(),
                        REG_OPTION_NON_VOLATILE,
                        access,
                        std::ptr::null(),
                        &mut handle,
                        std::ptr::null_mut(),
                    )
                } else {
                    RegOpenKeyExW(root, name.as_ptr(), 0, access, &mut handle)
                }
            };
            match status {
                ERROR_SUCCESS => Ok(Some(Key(handle))),
                ERROR_FILE_NOT_FOUND => Ok(None),
                code => Err(format!("cannot open registry key {key}: error {code}")),
            }
        }

        pub fn read(hive: Hive, key: &str, value: &str) -> Result<Option<RawValue>, String> {
            let Some(handle) = open(hive, key, false, false)? else {
                return Ok(None);
            };
            let name = wide(value);
            let mut kind = 0u32;
            let mut size = 0u32;
            // SAFETY: size query with a null buffer.
            let status = unsafe {
                RegQueryValueExW(
                    handle.0,
                    name.as_ptr(),
                    std::ptr::null(),
                    &mut kind,
                    std::ptr::null_mut(),
                    &mut size,
                )
            };
            match status {
                ERROR_SUCCESS => {}
                ERROR_FILE_NOT_FOUND => return Ok(None),
                code => return Err(format!("cannot read {key}\\{value}: error {code}")),
            }
            let mut data = vec![0u8; size as usize];
            // SAFETY: buffer is `size` bytes long.
            let status = unsafe {
                RegQueryValueExW(
                    handle.0,
                    name.as_ptr(),
                    std::ptr::null(),
                    &mut kind,
                    data.as_mut_ptr(),
                    &mut size,
                )
            };
            if status != ERROR_SUCCESS {
                return Err(format!("cannot read {key}\\{value}: error {status}"));
            }
            data.truncate(size as usize);
            Ok(Some(RawValue { kind, data }))
        }

        pub fn write(key: &str, value: &str, raw: &RawValue) -> Result<(), String> {
            let handle = open(Hive::CurrentUser, key, true, true)?
                .ok_or_else(|| format!("cannot create registry key {key}"))?;
            let name = wide(value);
            let len = u32::try_from(raw.data.len()).map_err(|_| "value too large".to_string())?;
            // SAFETY: data pointer/length describe a live buffer.
            let status = unsafe {
                RegSetValueExW(handle.0, name.as_ptr(), 0, raw.kind, raw.data.as_ptr(), len)
            };
            if status == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(format!("cannot write {key}\\{value}: error {status}"))
            }
        }

        pub fn delete(key: &str, value: &str) -> Result<(), String> {
            let Some(handle) = open(Hive::CurrentUser, key, true, false)? else {
                return Ok(());
            };
            let name = wide(value);
            // SAFETY: valid key handle and NUL-terminated name.
            match unsafe { RegDeleteValueW(handle.0, name.as_ptr()) } {
                ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
                code => Err(format!("cannot delete {key}\\{value}: error {code}")),
            }
        }

        pub fn delete_empty_key(key: &str) -> Result<(), String> {
            let name = wide(key);
            // SAFETY: NUL-terminated name. RegDeleteKeyW refuses a key that
            // still has subkeys, so this never removes anything else.
            match unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, name.as_ptr()) } {
                ERROR_SUCCESS | ERROR_FILE_NOT_FOUND => Ok(()),
                code => Err(format!("cannot delete key {key}: error {code}")),
            }
        }
    }

    #[cfg(not(windows))]
    mod imp {
        use super::{Hive, RawValue};
        pub fn read(_: Hive, _: &str, _: &str) -> Result<Option<RawValue>, String> {
            Ok(None)
        }
        pub fn write(_: &str, _: &str, _: &RawValue) -> Result<(), String> {
            Err("the registry exists only on Windows".to_string())
        }
        pub fn delete(_: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        pub fn delete_empty_key(_: &str) -> Result<(), String> {
            Ok(())
        }
    }

    /// Read a value: `None` when the key or value does not exist.
    pub fn read(hive: Hive, key: &str, value: &str) -> Result<Option<RawValue>, String> {
        imp::read(hive, key, value)
    }

    /// Write a value under HKCU (never HKLM), creating the key if needed.
    pub fn write(key: &str, value: &str, raw: &RawValue) -> Result<(), String> {
        imp::write(key, value, raw)
    }

    /// Delete a value under HKCU; a missing key or value is fine.
    pub fn delete(key: &str, value: &str) -> Result<(), String> {
        imp::delete(key, value)
    }

    /// Delete an HKCU key that has no subkeys (its values go with it).
    pub fn delete_empty_key(key: &str) -> Result<(), String> {
        imp::delete_empty_key(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEG: &str = r#""C:\clink\clink.bat" inject --autorun --quiet"#;

    #[test]
    fn chain_puts_ours_first_and_keeps_theirs() {
        assert_eq!(chain(None, SEG), SEG);
        assert_eq!(chain(Some("  "), SEG), SEG);
        assert_eq!(
            chain(Some("doskey /macrofile=x"), SEG),
            format!("{SEG} & doskey /macrofile=x")
        );
    }

    #[test]
    fn unchain_removes_only_ours() {
        let prev = "doskey /macrofile=x";
        assert_eq!(unchain(&chain(Some(prev), SEG), SEG).as_deref(), Some(prev));
        assert_eq!(unchain(SEG, SEG).as_deref(), Some(""));
        assert_eq!(
            unchain(&format!("echo a & {SEG}"), SEG).as_deref(),
            Some("echo a")
        );
        assert_eq!(unchain(prev, SEG), None);
    }

    #[test]
    fn raw_value_round_trips_text_and_state_json() {
        let raw = RawValue::from_text(2, "%USERPROFILE%\\x.cmd & ünï");
        assert_eq!(raw.text(), "%USERPROFILE%\\x.cmd & ünï");
        let state = State {
            key: "Software\\T".into(),
            segment: SEG.into(),
            written: "w".into(),
            previous: Some(raw),
        };
        assert_eq!(State::from_json(&state.to_json()), Some(state));
        let none = State {
            key: "k".into(),
            segment: "s".into(),
            written: "w".into(),
            previous: None,
        };
        assert_eq!(State::from_json(&none.to_json()), Some(none));
    }

    #[test]
    fn missing_clink_message_points_to_mw_run() {
        let msg = missing_clink_message();
        assert!(msg.contains("winget install chrisant996.Clink"));
        assert!(msg.contains("mw-run <command>"));
    }
}
