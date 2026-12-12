# Windows counterpart of scripts/test-isolated-home.sh: run the Rust tests
# with an empty fake HOME and no data-dir override, then fail if any test wrote
# under it or changed the real profile.
#
# On Windows `dirs` asks the OS for known folders and ignores HOME, so a fake
# HOME alone cannot catch a test that resolves the default store
# (%LOCALAPPDATA%\MemoryWhale) or a real PowerShell profile. The paths
# MemoryWhale may write in the real profile are snapshotted before and after.
#
# Usage: pwsh scripts/test-isolated-home.ps1 [cargo test arguments]
# Works in Windows PowerShell 5.1 too.
$ErrorActionPreference = 'Stop'

$cargoArgs = if ($args.Count -gt 0) { $args } else { @('-p', 'memorywhale-core', '-p', 'memorywhale-cli') }

$documents = [Environment]::GetFolderPath('MyDocuments')
$watched = @(
    (Join-Path $env:LOCALAPPDATA 'MemoryWhale'),
    (Join-Path $documents 'PowerShell'),
    (Join-Path $documents 'WindowsPowerShell'),
    (Join-Path $env:APPDATA 'Microsoft\Windows\PowerShell\PSReadLine')
) + (@('.bashrc', '.zshrc', '.config', '.agents', '.codex', '.claude', '.cursor',
        '.gemini', '.hermes', '.rho') | ForEach-Object { Join-Path $env:USERPROFILE $_ })

# A running Claude Code session keeps writing its own logs under ~\.claude.
# MemoryWhale only writes config there (settings, skills), so leave out the
# folders Claude Code updates by itself while tests run.
$claudeRuntime = @('projects', 'session-env', 'shell-snapshots', 'todos', 'statsig',
    'file-history', 'plans', 'ide', 'debug', 'logs', 'history.jsonl') |
    ForEach-Object { Join-Path (Join-Path $env:USERPROFILE '.claude') $_ }

function Test-ClaudeRuntime([string] $file) {
    foreach ($skip in $claudeRuntime) {
        if ($file -eq $skip -or $file.StartsWith($skip + '\', [StringComparison]::OrdinalIgnoreCase)) { return $true }
    }
    $false
}

function Get-Snapshot {
    $lines = foreach ($path in $watched) {
        if (Test-Path -LiteralPath $path) {
            Get-ChildItem -LiteralPath $path -Recurse -Force -File -ErrorAction SilentlyContinue |
                Where-Object { -not (Test-ClaudeRuntime $_.FullName) } |
                ForEach-Object { '{0}|{1}|{2}' -f $_.FullName, $_.Length, $_.LastWriteTimeUtc.Ticks }
            '{0}|exists' -f $path
        }
    }
    # cmd.exe AutoRun and Clink's script list: `mw hooks install cmd` writes
    # both, so tests must point it at a scratch key instead.
    foreach ($key in 'HKCU:\Software\Microsoft\Command Processor', 'HKCU:\Software\Clink') {
        $item = Get-Item -LiteralPath $key -ErrorAction SilentlyContinue
        if ($item) {
            foreach ($name in 'AutoRun', 'InstalledScripts') {
                $value = $item.GetValue($name, $null, 'DoNotExpandEnvironmentNames')
                if ($null -ne $value) { $lines = @($lines) + ('{0}\{1}|{2}' -f $key, $name, $value) }
            }
        }
    }
    @($lines | Sort-Object)
}

$before = Get-Snapshot
$fakeHome = Join-Path ([IO.Path]::GetTempPath()) ("mw-fake-home-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $fakeHome | Out-Null

$saved = @{}
foreach ($name in 'HOME', 'MEMORYWHALE_DATA_DIR', 'XDG_DATA_HOME', 'XDG_CONFIG_HOME', 'XDG_CACHE_HOME') {
    $saved[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
    [Environment]::SetEnvironmentVariable($name, $null, 'Process')
}
$env:HOME = $fakeHome
try {
    # cargo reports progress on stderr; under 'Stop', Windows PowerShell 5.1
    # turns a redirected stderr line into a terminating error.
    $ErrorActionPreference = 'Continue'
    & cargo test @cargoArgs
    $testExit = $LASTEXITCODE
} finally {
    $ErrorActionPreference = 'Stop'
    foreach ($name in $saved.Keys) {
        [Environment]::SetEnvironmentVariable($name, $saved[$name], 'Process')
    }
}

$failed = $false
$leaked = @(Get-ChildItem -LiteralPath $fakeHome -Recurse -Force -ErrorAction SilentlyContinue)
if ($leaked.Count -gt 0) {
    Write-Host 'error: tests wrote under HOME instead of a temporary directory:'
    $leaked | ForEach-Object { Write-Host ('  ~' + $_.FullName.Substring($fakeHome.Length)) }
    $failed = $true
}
Remove-Item -LiteralPath $fakeHome -Recurse -Force -ErrorAction SilentlyContinue

# A function returning an empty array yields $null (a clean CI runner has none
# of the watched paths), which Compare-Object refuses, so diff as sets instead.
$after = @(Get-Snapshot)
$before = @($before)
$changed = @($before | Where-Object { $after -notcontains $_ }) +
    @($after | Where-Object { $before -notcontains $_ })
if ($changed.Count -gt 0) {
    Write-Host 'error: tests changed the real profile:'
    $changed | ForEach-Object { ($_ -split '\|')[0] } | Sort-Object -Unique |
        ForEach-Object { Write-Host "  $_" }
    $failed = $true
}

if ($testExit -ne 0) { exit $testExit }
if ($failed) {
    Write-Host 'Set MEMORYWHALE_DATA_DIR (or HOME for spawned processes) to a temp dir in the test.'
    exit 1
}
Write-Host 'ok: tests left HOME and the real profile untouched'
