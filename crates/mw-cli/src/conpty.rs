//! Native Windows session recording through the pseudo-console (ConPTY).
//!
//! The Windows counterpart of running `script` on Unix: start the user's
//! shell inside a pseudo-console, relay the real console both ways, and copy
//! every byte the shell prints to the transcript file. The transcript holds the
//! same raw terminal stream `script` writes, so finalization, cleaning and
//! redaction stay shared with the Unix path.
//!
//! The shell runs in a Job Object with `KILL_ON_JOB_CLOSE`: if `mw` dies (the
//! terminal tab was closed), the shell and everything it started go with it
//! instead of running on, detached and unrecorded.

use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Console::{
    ClosePseudoConsole, CreatePseudoConsole, GetConsoleMode, GetConsoleScreenBufferInfo,
    GetStdHandle, ReadConsoleW, ResizePseudoConsole, SetConsoleCtrlHandler, SetConsoleMode,
    CONSOLE_MODE, CONSOLE_SCREEN_BUFFER_INFO, COORD, CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT,
    CTRL_C_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT, DISABLE_NEWLINE_AUTO_RETURN,
    ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_INPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING,
    ENABLE_WINDOW_INPUT, HPCON, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::{
    CreateProcessW, DeleteProcThreadAttributeList, GetCurrentProcess, GetCurrentProcessId,
    GetExitCodeProcess, GetProcessTimes, InitializeProcThreadAttributeList, OpenProcess,
    ResumeThread, UpdateProcThreadAttribute, WaitForSingleObject, CREATE_SUSPENDED,
    CREATE_UNICODE_ENVIRONMENT, EXTENDED_STARTUPINFO_PRESENT, INFINITE,
    LPPROC_THREAD_ATTRIBUTE_LIST, PROCESS_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, STARTF_USESTDHANDLES, STARTUPINFOEXW,
};

/// Shells `mw` knows how to start, by file stem.
const KNOWN_SHELLS: [&str; 3] = ["pwsh", "powershell", "cmd"];

/// The shell to record when no `--shell` was given: the shell `mw` was started
/// from (pwsh, Windows PowerShell or cmd), else `pwsh` if it is on PATH, else
/// Windows PowerShell, which ships with Windows.
pub fn default_shell() -> String {
    if let Some(parent) = parent_shell() {
        return parent;
    }
    if on_path("pwsh.exe") {
        "pwsh".to_string()
    } else {
        "powershell".to_string()
    }
}

/// Arguments `mw` adds when it starts `shell`: the startup banner is noise in
/// a transcript.
pub fn shell_args(shell: &str) -> Vec<String> {
    match shell_stem(shell).as_str() {
        "pwsh" | "powershell" => vec!["-NoLogo".to_string()],
        _ => Vec::new(),
    }
}

fn shell_stem(shell: &str) -> String {
    Path::new(shell)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(shell)
        .to_ascii_lowercase()
}

fn on_path(exe: &str) -> bool {
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).any(|dir| dir.join(exe).is_file()))
        .unwrap_or(false)
}

/// The parent process's name, if it is one of the known shells.
fn parent_shell() -> Option<String> {
    let stem = shell_stem(&parent_process()?.1);
    KNOWN_SHELLS.contains(&stem.as_str()).then_some(stem)
}

/// This process's parent: its pid and, if it is still running, its exe name.
fn parent_process() -> Option<(u32, String)> {
    // safety: plain Toolhelp snapshot walk over a zero-initialized, sized entry;
    // the snapshot handle is closed before returning.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let me = GetCurrentProcessId();
        let mut entries = Vec::new();
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                entries.push((entry.th32ProcessID, entry.th32ParentProcessID, name));
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
        let parent = entries.iter().find(|(pid, _, _)| *pid == me)?.1;
        let name = entries
            .iter()
            .find(|(pid, _, _)| *pid == parent)
            .map(|entry| entry.2.clone())
            .unwrap_or_default();
        Some((parent, name))
    }
}

/// Quote one argument for a Windows command line (the rules `CommandLineToArgvW`
/// and the MSVC runtime parse).
fn quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0;
    for ch in arg.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(backslashes));
                out.push(ch);
                backslashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('"');
    out
}

type Finalize = Box<dyn Fn() + Send + Sync>;
static ON_CLOSE: OnceLock<Finalize> = OnceLock::new();

unsafe extern "system" fn console_ctrl(kind: u32) -> windows_sys::core::BOOL {
    match kind {
        // Ctrl-C reaches the shell through the pseudo-console as input; the
        // recorder itself must not die on it (or on Ctrl-Break).
        CTRL_C_EVENT | CTRL_BREAK_EVENT => 1,
        CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT => {
            if let Some(finalize) = ON_CLOSE.get() {
                finalize();
            }
            // Windows ends the process once this returns; the job object then
            // takes the shell down with it.
            std::process::exit(0);
        }
        _ => 0,
    }
}

/// The Windows counterpart of `guard_parent_death`: run `finalize` and exit
/// when the console window is closed (or the user logs off), or when the
/// process that started `mw` dies, while a session is being recorded. A closed
/// terminal then leaves the row `interrupted`, not `recording`, and the job
/// object takes the recorded shell down as `mw` exits.
///
/// `finalize` must be idempotent and quick: Windows allows a close handler
/// about five seconds.
pub fn guard_interruption<F>(finalize: F)
where
    F: Fn() + Send + Sync + 'static,
{
    if ON_CLOSE.set(Box::new(finalize)).is_err() {
        return;
    }
    let Some(parent) = open_parent() else {
        return;
    };
    thread::spawn(move || {
        // safety: waiting on a process handle we own.
        unsafe { WaitForSingleObject(parent.as_raw_handle() as HANDLE, INFINITE) };
        if let Some(finalize) = ON_CLOSE.get() {
            finalize();
        }
        std::process::exit(0);
    });
}

/// A wait handle on the process that started us, if it is still running.
/// A parent already gone (`start mw`) is not watched: its pid may have been
/// reused, so the process must have been created before this one.
fn open_parent() -> Option<OwnedHandle> {
    let (pid, _) = parent_process()?;
    // safety: OpenProcess/GetProcessTimes with out-params we own; the handle is
    // owned (and closed) by the returned OwnedHandle.
    unsafe {
        let handle = OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        );
        if handle.is_null() {
            return None;
        }
        let parent = OwnedHandle::from_raw_handle(handle as _);
        let created = |process: HANDLE| {
            let (mut created, mut exited, mut kernel, mut user) =
                std::mem::zeroed::<(FILETIME, FILETIME, FILETIME, FILETIME)>();
            (GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) != 0).then(
                || (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime),
            )
        };
        let parent_created = created(parent.as_raw_handle() as HANDLE)?;
        let own_created = created(GetCurrentProcess())?;
        (parent_created <= own_created).then_some(parent)
    }
}

/// Restores the console modes `record` changed, however it returns.
struct ConsoleModes {
    input: Option<(HANDLE, CONSOLE_MODE)>,
    output: Option<(HANDLE, CONSOLE_MODE)>,
}

impl ConsoleModes {
    fn enter_raw() -> Self {
        // safety: GetStdHandle/GetConsoleMode/SetConsoleMode on our own std
        // handles; a non-console handle just fails GetConsoleMode.
        unsafe {
            let stdin = GetStdHandle(STD_INPUT_HANDLE);
            let stdout = GetStdHandle(STD_OUTPUT_HANDLE);
            let mut modes = ConsoleModes {
                input: None,
                output: None,
            };
            let mut mode: CONSOLE_MODE = 0;
            if GetConsoleMode(stdin, &mut mode) != 0 {
                // Raw VT input: keys (Ctrl-C included) go to the shell as bytes.
                SetConsoleMode(stdin, ENABLE_VIRTUAL_TERMINAL_INPUT | ENABLE_WINDOW_INPUT);
                modes.input = Some((stdin, mode));
            }
            if GetConsoleMode(stdout, &mut mode) != 0 {
                SetConsoleMode(
                    stdout,
                    mode | ENABLE_PROCESSED_OUTPUT
                        | ENABLE_VIRTUAL_TERMINAL_PROCESSING
                        | DISABLE_NEWLINE_AUTO_RETURN,
                );
                modes.output = Some((stdout, mode));
            }
            modes
        }
    }
}

impl Drop for ConsoleModes {
    fn drop(&mut self) {
        // safety: restoring modes we read from the same handles.
        unsafe {
            if let Some((handle, mode)) = self.input {
                SetConsoleMode(handle, mode);
            }
            if let Some((handle, mode)) = self.output {
                SetConsoleMode(handle, mode);
            }
        }
    }
}

/// The visible window size of our console, if stdout is one.
fn console_size() -> Option<COORD> {
    // safety: info is a plain out-struct; failure (not a console) returns None.
    unsafe {
        let mut info: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
        if GetConsoleScreenBufferInfo(GetStdHandle(STD_OUTPUT_HANDLE), &mut info) == 0 {
            return None;
        }
        let window = info.srWindow;
        Some(COORD {
            X: window.Right - window.Left + 1,
            Y: window.Bottom - window.Top + 1,
        })
    }
}

fn pipe() -> Result<(OwnedHandle, OwnedHandle), String> {
    let mut read: HANDLE = std::ptr::null_mut();
    let mut write: HANDLE = std::ptr::null_mut();
    // safety: CreatePipe fills both handles on success; we own them after.
    unsafe {
        if CreatePipe(&mut read, &mut write, std::ptr::null(), 0) == 0 {
            return Err(format!(
                "CreatePipe failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok((
            OwnedHandle::from_raw_handle(read as _),
            OwnedHandle::from_raw_handle(write as _),
        ))
    }
}

/// Whether this Windows can create a pseudo-console (10 1809 or later), for
/// `mw doctor`.
pub fn check() -> Result<(), String> {
    let (input_read, _input_write) = pipe()?;
    let (_output_read, output_write) = pipe()?;
    let mut hpc: HPCON = 0;
    // safety: valid pipe ends; the pseudo-console is closed right away.
    let hr = unsafe {
        CreatePseudoConsole(
            COORD { X: 80, Y: 25 },
            input_read.as_raw_handle() as HANDLE,
            output_write.as_raw_handle() as HANDLE,
            0,
            &mut hpc,
        )
    };
    if hr < 0 {
        return Err(format!(
            "no pseudo-console (HRESULT {hr:#x}): session recording needs Windows 10 1809 or later; \
             capture single commands with `mw hooks install powershell` or `mw-run <command>`"
        ));
    }
    drop(PseudoConsole(hpc));
    Ok(())
}

struct PseudoConsole(HPCON);

impl Drop for PseudoConsole {
    fn drop(&mut self) {
        // safety: closing the pseudo-console we created, once.
        unsafe { ClosePseudoConsole(self.0) }
    }
}

/// A job that kills every process in it once its last handle closes, i.e.
/// when `mw` exits or is killed.
fn kill_on_close_job() -> Option<OwnedHandle> {
    // safety: an unnamed job object configured with a zeroed, sized limit struct.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return None;
        }
        let job = OwnedHandle::from_raw_handle(job as _);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            job.as_raw_handle() as HANDLE,
            JobObjectExtendedLimitInformation,
            &limits as *const _ as *const _,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        (ok != 0).then_some(job)
    }
}

/// Start `shell` (with `args`) inside a pseudo-console, relay our console to it
/// and back, and append everything it prints to `transcript`. Blocks until the
/// shell exits and returns its exit code. The shell inherits this process's
/// environment, so callers set `MW_RECORDING`/`MW_TRANSCRIPT` beforehand.
pub fn record(shell: &str, args: &[String], transcript: &Path) -> Result<u32, String> {
    let mut log = File::create(transcript).map_err(|err| {
        format!(
            "failed to create transcript {}: {err}",
            transcript.display()
        )
    })?;

    let (pty_in_read, pty_in_write) = pipe()?;
    let (pty_out_read, pty_out_write) = pipe()?;
    let size = console_size().unwrap_or(COORD { X: 120, Y: 30 });
    let mut hpc: HPCON = 0;
    // safety: the pipe ends are valid; ConPTY duplicates them, so ours close below.
    let hr = unsafe {
        CreatePseudoConsole(
            size,
            pty_in_read.as_raw_handle() as HANDLE,
            pty_out_write.as_raw_handle() as HANDLE,
            0,
            &mut hpc,
        )
    };
    if hr < 0 {
        return Err(format!(
            "CreatePseudoConsole failed (HRESULT {hr:#x}); session recording needs Windows 10 1809 or later"
        ));
    }
    let pty = PseudoConsole(hpc);
    // The pseudo-console holds its own copies; keeping ours would stop the
    // output pipe from ever reaching EOF.
    drop(pty_in_read);
    drop(pty_out_write);

    let job = kill_on_close_job();
    let process = match spawn_in_pty(pty.0, shell, args) {
        Ok(process) => process,
        Err(err) => {
            // Leave nothing behind for a shell that never started.
            drop(log);
            let _ = std::fs::remove_file(transcript);
            return Err(err);
        }
    };
    let process_handle = process.process.as_raw_handle() as HANDLE;
    if let Some(job) = &job {
        // safety: both handles are live; failure (e.g. a restrictive parent
        // job) only loses the kill-on-close guarantee.
        unsafe { AssignProcessToJobObject(job.as_raw_handle() as HANDLE, process_handle) };
    }
    // safety: the main thread was created suspended so the job applies from
    // its first instruction.
    unsafe { ResumeThread(process.thread.as_raw_handle() as HANDLE) };

    let modes = ConsoleModes::enter_raw();
    // safety: registering a plain extern "system" handler.
    unsafe { SetConsoleCtrlHandler(Some(console_ctrl), 1) };

    // Shell output -> our stdout and the transcript.
    let output = thread::spawn(move || {
        let mut from_pty = File::from(pty_out_read);
        let mut stdout = std::io::stdout();
        let mut buf = [0u8; 8192];
        loop {
            match from_pty.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let _ = log.write_all(&buf[..n]);
                    let _ = stdout.write_all(&buf[..n]);
                    let _ = stdout.flush();
                }
            }
        }
        let _ = log.flush();
    });

    // Our stdin -> shell input. Not joined: a console read can't be woken, and
    // the process exits right after the session ends anyway.
    let to_pty = File::from(pty_in_write);
    let console_input = modes.input.map(|(handle, _)| handle as isize);
    thread::spawn(move || relay_input(console_input, to_pty));

    // Keep the pseudo-console the size of the real window.
    let done = Arc::new(AtomicBool::new(false));
    let resizer = modes.output.is_some().then(|| {
        let done = Arc::clone(&done);
        let hpc = pty.0;
        thread::spawn(move || {
            let mut last = size;
            while !done.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(200));
                if let Some(now) = console_size() {
                    if now.X != last.X || now.Y != last.Y {
                        // safety: hpc stays open until this thread is joined.
                        unsafe { ResizePseudoConsole(hpc, now) };
                        last = now;
                    }
                }
            }
        })
    });

    let mut code: u32 = 0;
    // safety: waiting on and reading the exit code of our own child process.
    unsafe {
        WaitForSingleObject(process_handle, INFINITE);
        GetExitCodeProcess(process_handle, &mut code);
    }
    done.store(true, Ordering::SeqCst);
    if let Some(resizer) = resizer {
        let _ = resizer.join();
    }
    // Closing the pseudo-console flushes its last output and ends the pipe.
    drop(pty);
    let _ = output.join();
    // safety: unregister the handler added above.
    unsafe { SetConsoleCtrlHandler(Some(console_ctrl), 0) };
    drop(modes);
    drop(job);
    Ok(code)
}

struct Child {
    process: OwnedHandle,
    thread: OwnedHandle,
}

fn spawn_in_pty(hpc: HPCON, shell: &str, args: &[String]) -> Result<Child, String> {
    let mut command_line = quote_arg(shell);
    for arg in args {
        command_line.push(' ');
        command_line.push_str(&quote_arg(arg));
    }
    let mut wide: Vec<u16> = command_line.encode_utf16().chain(Some(0)).collect();

    // safety: the attribute list buffer is sized by the first call, initialized,
    // given the pseudo-console, used by CreateProcessW and deleted after.
    unsafe {
        let mut bytes: usize = 0;
        InitializeProcThreadAttributeList(std::ptr::null_mut(), 1, 0, &mut bytes);
        // usize elements: the list holds pointers, so it must be pointer-aligned.
        let mut buffer = vec![0usize; bytes.div_ceil(std::mem::size_of::<usize>())];
        let list = buffer.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST;
        if InitializeProcThreadAttributeList(list, 1, 0, &mut bytes) == 0 {
            return Err(format!(
                "InitializeProcThreadAttributeList failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        if UpdateProcThreadAttribute(
            list,
            0,
            PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
            hpc as *const _,
            std::mem::size_of::<HPCON>(),
            std::ptr::null_mut(),
            std::ptr::null(),
        ) == 0
        {
            let err = std::io::Error::last_os_error();
            DeleteProcThreadAttributeList(list);
            return Err(format!("UpdateProcThreadAttribute failed: {err}"));
        }

        let mut startup: STARTUPINFOEXW = std::mem::zeroed();
        startup.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
        // Without this a shell started from a redirected `mw` (tests, CI)
        // would inherit those redirected handles instead of the pseudo-console.
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.StartupInfo.hStdInput = INVALID_HANDLE_VALUE;
        startup.StartupInfo.hStdOutput = INVALID_HANDLE_VALUE;
        startup.StartupInfo.hStdError = INVALID_HANDLE_VALUE;
        startup.lpAttributeList = list;

        let mut info: PROCESS_INFORMATION = std::mem::zeroed();
        let ok = CreateProcessW(
            std::ptr::null(),
            wide.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | CREATE_SUSPENDED,
            std::ptr::null(),
            std::ptr::null(),
            &startup.StartupInfo,
            &mut info,
        );
        let err = std::io::Error::last_os_error();
        DeleteProcThreadAttributeList(list);
        if ok == 0 {
            return Err(format!("failed to launch {command_line}: {err}"));
        }
        Ok(Child {
            process: OwnedHandle::from_raw_handle(info.hProcess as _),
            thread: OwnedHandle::from_raw_handle(info.hThread as _),
        })
    }
}

/// Copy keyboard input to the shell. A console is read as UTF-16 and sent as
/// UTF-8 (what the pseudo-console expects); a pipe or file is copied as is.
fn relay_input(console: Option<isize>, mut to_pty: File) {
    match console {
        Some(handle) => {
            let mut units = [0u16; 1024];
            let mut pending_high: Option<u16> = None;
            loop {
                let mut read: u32 = 0;
                // safety: reading into a buffer we own from our console input.
                let ok = unsafe {
                    ReadConsoleW(
                        handle as HANDLE,
                        units.as_mut_ptr() as *mut _,
                        units.len() as u32,
                        &mut read,
                        std::ptr::null(),
                    )
                };
                if ok == 0 {
                    break;
                }
                let mut chunk: Vec<u16> = pending_high.take().into_iter().collect();
                chunk.extend_from_slice(&units[..read as usize]);
                // Hold a trailing high surrogate until its pair arrives.
                if let Some(&last) = chunk.last() {
                    if (0xD800..0xDC00).contains(&last) {
                        pending_high = chunk.pop();
                    }
                }
                let text = String::from_utf16_lossy(&chunk);
                if to_pty.write_all(text.as_bytes()).is_err() {
                    break;
                }
            }
        }
        None => {
            let mut stdin = std::io::stdin();
            let mut buf = [0u8; 4096];
            loop {
                match stdin.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if to_pty.write_all(&buf[..n]).is_err() {
                            break;
                        }
                    }
                }
            }
        }
    }
    // Closing the input pipe ends the whole pseudo-console, shell included.
    // Piped input that ran out (a script, a test) must not cut the shell off
    // before it has read it, so the handle stays open until mw exits.
    std::mem::forget(to_pty);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_windows_arguments() {
        assert_eq!(quote_arg("pwsh"), "pwsh");
        assert_eq!(
            quote_arg(r"C:\Program Files\PowerShell\7\pwsh.exe"),
            r#""C:\Program Files\PowerShell\7\pwsh.exe""#
        );
        assert_eq!(quote_arg(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(quote_arg(r"dir\ x\"), r#""dir\ x\\""#);
        assert_eq!(quote_arg(""), r#""""#);
    }

    #[test]
    fn powershell_starts_without_banner() {
        assert_eq!(shell_args("pwsh"), vec!["-NoLogo"]);
        assert_eq!(shell_args(r"C:\x\powershell.exe"), vec!["-NoLogo"]);
        assert!(shell_args("cmd").is_empty());
    }
}
