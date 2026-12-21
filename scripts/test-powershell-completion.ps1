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
Assert-MwSuggestion 'mw hooks ' 'install'
Assert-MwSuggestion 'mw global ' 'status'
Assert-MwSuggestion 'mw knowledge ' 'add'
Assert-MwSuggestion 'mw play' 'playbook'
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
