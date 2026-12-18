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
Assert-MwSuggestion 'mw onboard ' '--json'
Assert-MwSuggestion 'mw onboard --j' '--json'
$afterOnboardJson = (TabExpansion2 'mw onboard --json ' 18).CompletionMatches.CompletionText
if ($afterOnboardJson -contains '--json') { throw "Unexpected --json after 'mw onboard --json '" }
foreach ($name in 'powershell','pwsh','cmd') {
    Assert-MwSuggestion 'mw hooks install ' $name
    Assert-MwSuggestion 'mw --shell ' $name
}
