# Dot-source this file from $PROFILE to enable tab completion for mw.
Register-ArgumentCompleter -Native -CommandName mw -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)

    # Only count arguments before the word being edited.
    $start = $cursorPosition - $wordToComplete.Length
    $before = @($commandAst.CommandElements | Where-Object { $_.Extent.EndOffset -le $start })
    $shells = 'pwsh', 'powershell', 'cmd'
    $commands = @'
list show mark remember memory knowledge playbook rm prune audit share handoff discard replay demo
export import push pull checkpoint snapshot context prompt agent ask search explain link unlink links
pet tui sync-mempalace git-fix github doctor global status hooks integrate feedback case
compare timeline recall recipe retention contradictions recap health preview onboard
--live --autosave --notes --shell --version --help
'@ -split '\s+'

    if ($before.Count -eq 1) {
        $choices = $commands
    } elseif ($before.Count -ge 3 -and $before[1].Extent.Text -eq 'integrate' -and
              $before[2].Extent.Text -in 'claude', 'claude-code') {
        $options = @($before | Select-Object -Skip 3 | ForEach-Object { $_.Extent.Text })
        if ($options.Count -eq 0) {
            $choices = '--revert', '--on'
        } elseif ($options.Count -eq 1 -and $options[0] -eq '--revert') {
            $choices = @('--on')
        } elseif (($options.Count -eq 1 -and $options[0] -eq '--on') -or
                  ($options.Count -eq 2 -and $options[0] -eq '--revert' -and $options[1] -eq '--on')) {
            # Read only literal Host aliases. Never run ssh or evaluate config directives.
            $userHome = if ($env:OS -eq 'Windows_NT') { $env:USERPROFILE } else { $env:HOME }
            if (-not $userHome) { return }
            $config = Join-Path $userHome '.ssh/config'
            if (-not (Test-Path -LiteralPath $config -PathType Leaf)) { return }
            $choices = foreach ($line in Get-Content -LiteralPath $config -ErrorAction SilentlyContinue) {
                if ($line -match '^\s*Host(?:\s*=\s*|\s+)([^#]+)') {
                    foreach ($aliasName in ($Matches[1] -split '\s+')) {
                        if ($aliasName -cmatch '^[a-zA-Z0-9_][a-zA-Z0-9_.-]*$') { $aliasName }
                    }
                }
            }
            $choices = $choices | Select-Object -Unique
        } else {
            return
        }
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
            'checkpoint' { 'create', 'list', 'inspect', 'verify', 'compare', 'restore', 'delete' }
            'health'    { '--json' }
            'onboard'   { '--json' }
            'preview'   { 'get_context', 'recent_errors', 'search_memory', 'similar_failures', 'stats' }
            'ask'       { '--preview', '--no-open', '--chat', '--session' }
            'hooks'     { 'install', 'uninstall', 'remove', 'status' }
            'integrate' { 'claude', 'claude-code', 'hermes', 'rho', 'codex', 'cursor', 'gemini', 'pi', 'delphin' }
            'github' { 'context', 'import-pr', 'search', 'compare', 'delete' }
            'global'    { 'on', 'off', 'status' }
            'prompt'    { '--explain', '--explain-to', '--examples', '--learn', '--lookup', '--practice', '--model', '--memory', '--teach', '--vocabulary', '--forget', '--help' }
            'playbook'  { '--repo', '--limit', '--max-chars', '--explain', '--json', '--into' }
            'knowledge' { 'import', 'pending', 'approve', 'keep', 'reject', 'add', 'list', 'search', 'export', 'rm', 'doctor' }
            'feedback'  { 'add', 'list', 'show', 'undo' }
            'case'      { 'create', 'show', 'list', 'export' }
            '--shell'   { $shells }
        }
    } elseif ($before.Count -ge 3 -and $before[1].Extent.Text -eq 'prompt' -and
              $before[2].Extent.Text -in '--lookup', '--practice') {
        if ($before.Count -eq 3) {
            $choices = '--language'
        } elseif ($before.Count -eq 4 -and $before[3].Extent.Text -eq '--language') {
            $choices = 'en', 'es', 'fr', 'de', 'pt', 'zh', 'ja'
        } else {
            return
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
