# Test the native completer without loading a user profile or invoking mw.
param([string] $Completion = "$PSScriptRoot/../crates/mw-cli/shell/mw-completion.ps1")
$ErrorActionPreference = 'Stop'
. $Completion
function Assert-MwSuggestion([string] $Line, [string] $Expected) {
    $words = (TabExpansion2 $Line $Line.Length).CompletionMatches.CompletionText
    if ($words -notcontains $Expected) { throw "Missing $Expected after '$Line' in $words" }
}
Assert-MwSuggestion 'mw ' 'search'
Assert-MwSuggestion 'mw sea' 'search'
# Use only synthetic aliases, including on Windows where $HOME follows USERPROFILE.
$originalHome = $env:HOME
$originalProfile = $env:USERPROFILE
$tempHome = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
try {
    $env:HOME = $tempHome
    $env:USERPROFILE = $tempHome
    $ssh = New-Item -ItemType Directory -Path (Join-Path $tempHome '.ssh') -Force
    foreach ($client in 'claude', 'claude-code') {
        Assert-MwSuggestion "mw integrate $client " '--revert'
        Assert-MwSuggestion "mw integrate $client " '--on'
        Assert-MwSuggestion "mw integrate $client --r" '--revert'
        Assert-MwSuggestion "mw integrate $client --o" '--on'
        # Windows PowerShell 5.1 does not dispatch a bare -- to native completers.
        if ($PSVersionTable.PSEdition -eq 'Core') {
            Assert-MwSuggestion "mw integrate $client --" '--revert'
            Assert-MwSuggestion "mw integrate $client --" '--on'
        }
    }
    $hostsLine = 'mw integrate claude --on '
    $missing = (TabExpansion2 $hostsLine $hostsLine.Length).CompletionMatches.CompletionText
    if ($missing -contains 'dev-a') { throw 'Suggested a host without a config' }
    @(
        '  Host dev-a dev-b *.internal !blocked foo? # note'
        '    HostName private.example'
        'HOST=prod.example'
        'Host dev-a -option bad;name'
    ) | Set-Content -LiteralPath (Join-Path $ssh.FullName 'config') -Encoding ascii
    $hostsFound = @((TabExpansion2 $hostsLine $hostsLine.Length).CompletionMatches.CompletionText)
    if (($hostsFound -join ',') -cne 'dev-a,dev-b,prod.example') { throw "Unexpected hosts: $hostsFound" }
    $partialHost = 'mw integrate claude-code --revert --on pro'
    $filtered = (TabExpansion2 $partialHost $partialHost.Length).CompletionMatches.CompletionText
    if (($filtered -join ',') -cne 'prod.example') { throw "Unexpected filtered hosts: $filtered" }
    $afterHost = 'mw integrate claude --on dev-a '
    foreach ($word in (TabExpansion2 $afterHost $afterHost.Length).CompletionMatches.CompletionText) {
        if ($word -in ($hostsFound + @('--on','--revert'))) { throw "Unexpected completion after host: $word" }
    }
} finally {
    $env:HOME = $originalHome
    $env:USERPROFILE = $originalProfile
    Remove-Item -LiteralPath $tempHome -Recurse -Force
}
Assert-MwSuggestion 'mw hooks ' 'install'
Assert-MwSuggestion 'mw global ' 'status'
Assert-MwSuggestion 'mw knowledge ' 'add'
Assert-MwSuggestion 'mw play' 'playbook'
Assert-MwSuggestion 'mw prompt --explain-' '--explain-to'
Assert-MwSuggestion 'mw playbook ' '--explain'
Assert-MwSuggestion 'mw playbook --in' '--into'
Assert-MwSuggestion 'mw feedback ' 'list'
Assert-MwSuggestion 'mw case ' 'create'
Assert-MwSuggestion 'mw recap ' '--week'
Assert-MwSuggestion 'mw recap ' '--yesterday'
Assert-MwSuggestion 'mw health ' '--json'
Assert-MwSuggestion 'mw ask ' '--preview'
Assert-MwSuggestion 'mw preview get_' 'get_context'
Assert-MwSuggestion 'mw preview rec' 'recent_errors'
Assert-MwSuggestion 'mw onboard ' '--json'
Assert-MwSuggestion 'mw onboard --j' '--json'
$afterOnboardJson = (TabExpansion2 'mw onboard --json ' 18).CompletionMatches.CompletionText
if ($afterOnboardJson -contains '--json') { throw "Unexpected --json after 'mw onboard --json '" }
foreach ($name in 'powershell','pwsh','cmd') {
    Assert-MwSuggestion 'mw hooks install ' $name
    Assert-MwSuggestion 'mw --shell ' $name
}
Assert-MwSuggestion 'mw recap ' '--json'
Assert-MwSuggestion 'mw recap --j' '--json'
Assert-MwSuggestion 'mw recap --week ' '--json'
Assert-MwSuggestion 'mw recap --yesterday ' '--json'
Assert-MwSuggestion 'mw recap --week --j' '--json'
Assert-MwSuggestion 'mw recap --json ' '--yesterday'
Assert-MwSuggestion 'mw recap --json ' '--week'
Assert-MwSuggestion 'mw recap --json --w' '--week'
Assert-MwSuggestion 'mw recap --json --y' '--yesterday'
$afterRecapJson = (TabExpansion2 'mw recap --json ' 16).CompletionMatches.CompletionText
if ($afterRecapJson -contains '--json') { throw "Unexpected --json after 'mw recap --json '" }
$afterRecapMarkdown = (TabExpansion2 'mw recap --markdown ' 20).CompletionMatches.CompletionText
if ($afterRecapMarkdown -contains '--json') { throw "Unexpected --json after 'mw recap --markdown '" }
$afterRecapWeekJson = (TabExpansion2 'mw recap --week --json ' 23).CompletionMatches.CompletionText
if ($afterRecapWeekJson -contains '--json' -or $afterRecapWeekJson -contains '--week' -or $afterRecapWeekJson -contains '--yesterday') { throw "Unexpected recap flag after 'mw recap --week --json '" }
foreach ($client in 'claude','claude-code','hermes','rho','codex','cursor','gemini','pi','delphin') {
    Assert-MwSuggestion 'mw integrate ' $client
}
Assert-MwSuggestion 'mw integrate ge' 'gemini'
$afterIntegrateClient = (TabExpansion2 'mw integrate gemini ' 20).CompletionMatches.CompletionText
if ($afterIntegrateClient -contains 'gemini' -or $afterIntegrateClient -contains 'claude') { throw "Unexpected client name after 'mw integrate gemini '" }
