# Package the Windows release zip, verify its layout, smoke-test the unpacked
# binaries, and write a shasum-style checksum. The Windows counterpart of the
# tarball, smoke, and checksum steps in .github/workflows/release.yml.
#
# Usage: pwsh scripts/package-windows-release.ps1 -Version 0.39.0 `
#          [-Target x86_64-pc-windows-msvc] [-BinDir target\<target>\release] [-Python python]
# Writes memorywhale-<version>-<target>.zip and .zip.sha256 in the current
# directory, and `asset=<zip>` to $GITHUB_OUTPUT when it is set.
param(
    [Parameter(Mandatory)] [string] $Version,
    [string] $Target = 'x86_64-pc-windows-msvc',
    [string] $BinDir = '',
    [string] $Python = 'python'
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem

$binaries = 'mw', 'mw-remember', 'mw-serve', 'mw-view', 'mw-recover', 'mw-run', 'mw-screenshot', 'mw-mcp'
if (-not $BinDir) { $BinDir = Join-Path 'target' (Join-Path $Target 'release') }
$name = "memorywhale-$Version-$Target"
$zip = "$name.zip"
$work = Join-Path ([IO.Path]::GetTempPath()) ("mw-package-" + [guid]::NewGuid())
$staging = Join-Path $work $name

try {
    # Same layout as the tarballs: <name>/bin/*, README.md, LICENSE.
    New-Item -ItemType Directory -Path (Join-Path $staging 'bin') | Out-Null
    foreach ($b in $binaries) {
        Copy-Item -LiteralPath (Join-Path $BinDir "$b.exe") -Destination (Join-Path $staging 'bin')
    }
    Copy-Item README.md, LICENSE, crates/mw-cli/shell/mw-completion.ps1 -Destination $staging
    if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip }
    [IO.Compression.ZipFile]::CreateFromDirectory($staging, (Join-Path (Get-Location) $zip),
        [IO.Compression.CompressionLevel]::Optimal, $true)

    # The archive must hold exactly the expected entries under one root folder.
    $archive = [IO.Compression.ZipFile]::OpenRead((Join-Path (Get-Location) $zip))
    try {
        $entries = @($archive.Entries | ForEach-Object { $_.FullName -replace '\\', '/' })
    } finally {
        $archive.Dispose()
    }
    $expected = @($binaries | ForEach-Object { "$name/bin/$_.exe" }) + "$name/README.md", "$name/LICENSE", "$name/mw-completion.ps1"
    foreach ($entry in $expected) {
        if ($entries -notcontains $entry) { throw "zip is missing $entry" }
    }
    $stray = @($entries | Where-Object { -not $_.StartsWith("$name/") })
    if ($stray.Count -gt 0) { throw "zip has entries outside ${name}/: $($stray -join ', ')" }

    # Smoke-test what a user unpacks, not the build directory.
    $unpacked = Join-Path $work 'unpacked'
    [IO.Compression.ZipFile]::ExtractToDirectory((Join-Path (Get-Location) $zip), $unpacked)
    & ./scripts/test-powershell-completion.ps1 -Completion (Join-Path $unpacked "$name/mw-completion.ps1")
    & $Python scripts/smoke-release.py (Join-Path $unpacked "$name\bin") $Version
    if ($LASTEXITCODE -ne 0) { throw "release smoke test failed" }

    # shasum -a 256 format, so every platform's .sha256 reads the same.
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText((Join-Path (Get-Location) "$zip.sha256"), "$hash  $zip`n")
    Get-Content -LiteralPath "$zip.sha256"
    if ($env:GITHUB_OUTPUT) { Add-Content -LiteralPath $env:GITHUB_OUTPUT -Value "asset=$zip" }
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
