# The desktop app

The MemoryWhale app is a window onto the same local store the CLI and the agent
hooks write to. It shows what your coding agents were told, the commands and
output behind it, and the lessons you saved. Nothing leaves your machine.

## Install

Each release from 0.23 on attaches the app next to the CLI archives on the
[releases page](https://github.com/wuisabel-gif/MemWhale/releases).

**macOS (Apple silicon and Intel).** Download `MemoryWhale-<version>-macos.dmg`,
open it, and drag MemoryWhale to Applications. The app is signed ad hoc but not
notarized, so the first time macOS says it cannot check it. Open
**System Settings → Privacy & Security**, scroll to the message about
MemoryWhale, and choose **Open Anyway**. From a terminal, this does the same:

```bash
xattr -dr com.apple.quarantine /Applications/MemoryWhale.app
```

**Linux (x86_64).** Install the Debian package, or run the AppImage:

```bash
sudo apt install ./memorywhale-desktop_<version>_amd64.deb
```

```bash
chmod +x MemoryWhale-<version>-x86_64.AppImage && ./MemoryWhale-<version>-x86_64.AppImage
```

**Windows 10 and 11 (x64), from the release after 0.38.0.** Download
`MemoryWhale-<version>-x64-setup.exe` and run it. It installs for the current
user, with no administrator prompt, and uses the WebView2 runtime that Windows
already has (the installer fetches it if it is missing). The installer is not
code-signed, so SmartScreen may say "Windows protected your PC": choose
**More info**, then **Run anyway**. Check the download against
`MemoryWhale-<version>-x64-setup.exe.sha256` first if you like:

```powershell
(Get-FileHash .\MemoryWhale-<version>-x64-setup.exe -Algorithm SHA256).Hash
```

The app does not install the CLI. Install that as the
[README](../../README.md#install) describes, then connect your agents with
`mw integrate claude` (or `codex`, `cursor`, `gemini`, `rho`).

## The tray, the hotkey, and start at login

Closing the window keeps MemoryWhale in the menu bar (macOS) or the
notification area of the taskbar (Windows and Linux), watching for new notes.
Click the whale to bring the window back, or press **Ctrl+Alt+Shift+M**
(**Cmd+Option+Shift+M** on macOS) from any app. If another app already owns
that shortcut, the tray still works.
Opening MemoryWhale again from the Start menu, the dock, or your launcher
brings back the window that is already running rather than starting a second
copy.

The tray menu has **Start at Login**, off until you turn it on. When it is on,
MemoryWhale starts with your session and waits in the tray without opening a
window. On Windows it adds a `MemoryWhale` entry under
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`; on macOS a launch agent;
on Linux an autostart `.desktop` file. Untick it to remove the entry.

## Build it yourself

You need Rust, Node 22, and on Linux the WebKitGTK libraries listed in
[DEBUG.md](../project/DEBUG.md). On Windows you need the MSVC build tools;
WebView2 is already part of Windows 10 and 11.

```bash
npm ci && npm run tauri:build
```

The bundles land in `target/release/bundle/`. On Windows,
`npx tauri build --bundles nsis` builds only the installer, into
`target\release\bundle\nsis\`; the first build downloads the NSIS tools.
`npm run tauri:dev` runs it with live reload, and `npm run dev` previews the
interface in a browser with sample data.

## Where the data comes from

The app opens the default store (`%LOCALAPPDATA%\MemoryWhale` on Windows,
`~/Library/Application Support/MemoryWhale` on macOS, `~/.local/share/MemoryWhale`
on Linux), or the one in `MEMORYWHALE_DATA_DIR`, and runs
the same schema migrations as the CLI. Captured text is redacted again before it
is shown. Search ranks memories on this machine; if a local
[Ollama](https://ollama.com) is running with `nomic-embed-text`, it also uses
those embeddings and caches them in the store.

Open a command's details from Search or the command list with Enter. The drawer
focuses its Close button. Press Escape or activate Close to return focus to the
original command button if it is still available, even after opening a related run.

The Lessons page shows each lesson with who saved it and what the store has
observed about it since: `no evidence`, `thin: helpful 1`, or
`trusted: helpful 2, worked 3`. The words and the counts are the ones
`mw memory evidence` prints; [lesson evidence](../reference/lesson-evidence.md)
explains them. They describe the lesson and change nothing about it.
