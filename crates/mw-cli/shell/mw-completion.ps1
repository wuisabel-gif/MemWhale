# Dot-source this file from $PROFILE to enable tab completion for mw.
Register-ArgumentCompleter -Native -CommandName mw -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)

    # Only count arguments before the word being edited.
    $start = $cursorPosition - $wordToComplete.Length
    $before = @($commandAst.CommandElements | Where-Object { $_.Extent.EndOffset -le $start })
    $shells = 'pwsh', 'powershell', 'cmd'
    $commands = @'
list show mark remember memory knowledge playbook rm prune audit share handoff discard replay demo
export import push pull snapshot context agent ask search explain link unlink links
pet tui sync-mempalace git-fix github doctor global status hooks integrate feedback case
compare timeline recall recipe retention contradictions recap health preview onboard
--live --autosave --notes --shell --version --help
'@ -split '\s+'

    if ($before.Count -eq 1) {
        $choices = $commands
    } elseif ($before.Count -ge 2 -and $before[1].Extent.Text -eq 'recap') {
        $dateUsed = $false
        $formatUsed = $false
        for ($i = 2; $i -lt $before.Count; $i++) {
            $arg = $before[$i].Extent.Text
            if ($arg -eq '--yesterday' -or $arg -eq '--week') {
                $dateUsed = $true
            } elseif ($arg -eq '--json' -or $arg -eq '--markdown') {
                $formatUsed = $true
            }
        }
        $choices = @()
        if (-not $dateUsed) {
            $choices += '--yesterday', '--week'
        }
        if (-not $formatUsed) {
            $choices += '--json'
        }
    } elseif ($before.Count -eq 2) {
        $choices = switch ($before[1].Extent.Text) {
            'health'    { '--json' }
            'onboard'   { '--json' }
            'preview'   { 'get_context', 'recent_errors', 'search_memory', 'similar_failures', 'stats' }
            'ask'       { '--preview', '--no-open', '--chat', '--session' }
            'hooks'     { 'install', 'uninstall', 'remove', 'status' }
            'integrate' { 'claude', 'claude-code', 'hermes', 'rho', 'codex', 'cursor', 'gemini', 'pi', 'delphin' }
            'global'    { 'on', 'off', 'status' }
            'playbook'  { '--repo', '--limit', '--max-chars', '--explain', '--json', '--into' }
            'knowledge' { 'import', 'pending', 'approve', 'keep', 'reject', 'add', 'list', 'search', 'export', 'rm', 'doctor' }
            'feedback'  { 'add', 'list', 'show', 'undo' }
            'case'      { 'create', 'show', 'list', 'export' }
            '--shell'   { $shells }
        }
    } elseif ($before.Count -eq 3 -and $before[1].Extent.Text -eq 'hooks' -and
              $before[2].Extent.Text -in 'install', 'uninstall', 'remove', 'status') {
        $choices = $shells
    } else {
        return
    }

    foreach ($choice in $choices) {
        if ($choice.StartsWith($wordToComplete, [StringComparison]::OrdinalIgnoreCase)) {
            [System.Management.Automation.CompletionResult]::new($choice, $choice, 'ParameterValue', $choice)
        }
    }
}
