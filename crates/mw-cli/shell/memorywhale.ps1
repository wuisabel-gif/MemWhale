# MemoryWhale lightweight capture hook (PowerShell).
#
# Records every interactive command — the command line, working directory,
# exit code and duration — into the local MemoryWhale database. When a
# command fails with PowerShell errors, their text (message, category and
# error id, size-capped, redacted by mw-remember) is kept as the run's stderr
# so `mw search` and `mw context --last-error` can find it. It never captures
# normal output, or a native program's stderr; use `mw-run <cmd>` for that.
#
# Managed by `mw hooks install pwsh` / `mw hooks uninstall pwsh`; you normally
# don't dot-source this by hand.
#
# Toggle off for one session:   $env:MW_HOOK_OFF = 1
# Everything stays local and is never uploaded.
#
# Mechanism: we wrap the `prompt` function. PowerShell has no "command
# executed" event that is portable across Windows PowerShell 5.1 and
# PowerShell 7+ (PSReadLine handlers and Register-EngineEvent differ between
# them), but `prompt` runs once before every prompt is drawn — i.e. right
# after the previous command finishes. `Get-History` then gives us that
# command's text and start/end time (duration), and we read $LASTEXITCODE/$?
# for its result. This is the widely-compatible approach. New entries in
# $Error since the previous prompt are the errors that command raised.

if (-not $global:__MW_HOOK_LOADED) {
    $global:__MW_HOOK_LOADED = 1
    $global:__MW_LAST_HISTORY_ID = 0
    # The newest $Error entry and $LASTEXITCODE as of the previous prompt, so
    # the next prompt can tell what the command in between added or changed.
    $global:__MW_ERROR_MARK = $(if ($global:Error.Count) { $global:Error[0] } else { $null })
    $global:__MW_PREV_EXIT = $global:LASTEXITCODE
    # Quote one argument for the Windows command line (CommandLineToArgvW
    # rules, which .NET also applies on Linux and macOS). Start-Process joins
    # an -ArgumentList array with bare spaces, which split and unquoted
    # every argument that contained a space or a quote.
    $global:__MW_QUOTE = {
        param([string] $a)
        if ($a -ne '' -and $a -notmatch '[\s"]') { return $a }
        $a = $a -replace '(\\*)"', '$1$1\"'
        $a = $a -replace '(\\+)$', '$1$1'
        '"' + $a + '"'
    }
    # Keep the user's existing prompt so we don't change how it looks. Fall
    # back to the PowerShell default if there isn't one.
    if (Test-Path Function:\prompt) {
        $global:__MW_ORIG_PROMPT = (Get-Item Function:\prompt).ScriptBlock
    } else {
        $global:__MW_ORIG_PROMPT = {
            "PS $($executionContext.SessionState.Path.CurrentLocation)$('>' * ($nestedPromptLevel + 1)) "
        }
    }

    function global:prompt {
        # FIRST line: snapshot the result of the command the user just ran,
        # before anything below can clobber it. We hand both back untouched
        # at the end so the exit code the user sees is never changed.
        $mwLastSuccess = $?
        $mwLastExit = $global:LASTEXITCODE

        try {
            # MW_RECORDING = inside a full `mw` capture session (double-capture
            # guard). MW_HOOK_OFF = user disabled this shell.
            if (-not $env:MW_HOOK_OFF -and -not $env:MW_RECORDING) {
                $h = Get-History -Count 1 -ErrorAction Ignore
                # Only record a *new* history entry (prompt fires on empty
                # ENTER too, which leaves history unchanged).
                if ($h -and $h.Id -gt $global:__MW_LAST_HISTORY_ID) {
                    $global:__MW_LAST_HISTORY_ID = $h.Id
                    $cmd = $h.CommandLine
                    # Don't record our own bookkeeping.
                    if ($cmd -and $cmd -notmatch '^\s*mw-remember') {
                        $bin = (Get-Command mw-remember -ErrorAction Ignore).Source
                        if (-not $bin) {
                            $local = Join-Path $HOME '.local/bin/mw-remember'
                            if (Test-Path $local) { $bin = $local }
                        }
                        if ($bin) {
                            # Errors this command raised: $Error is newest
                            # first, so walk it until the entry that was
                            # newest at the previous prompt. Keep at most 5.
                            $mwErrors = @()
                            foreach ($e in $global:Error) {
                                if ([object]::ReferenceEquals($e, $global:__MW_ERROR_MARK)) { break }
                                $mwErrors += $e
                                if ($mwErrors.Count -ge 5) { break }
                            }
                            # Exit code: success is 0. A native program that
                            # failed sets $LASTEXITCODE; a stale value left by
                            # an earlier program must not be reused, so trust
                            # it only if it changed or no PowerShell error
                            # explains the failure. Otherwise a cmdlet failed: 1.
                            if ($mwLastSuccess) { $code = 0 }
                            elseif ($null -ne $mwLastExit -and $mwLastExit -ne 0 -and
                                    ($mwLastExit -ne $global:__MW_PREV_EXIT -or $mwErrors.Count -eq 0)) {
                                $code = $mwLastExit
                            } else { $code = 1 }
                            # The error tail, oldest first, laid out like
                            # PowerShell prints it so a pasted message matches.
                            $mwStderr = ''
                            if (-not $mwLastSuccess -and $mwErrors.Count -gt 0) {
                                [array]::Reverse($mwErrors)
                                $mwStderr = ($mwErrors | ForEach-Object {
                                    if ($_ -is [System.Management.Automation.ErrorRecord]) {
                                        "$($_.Exception.Message)`n" +
                                        "    + CategoryInfo          : $($_.CategoryInfo)`n" +
                                        "    + FullyQualifiedErrorId : $($_.FullyQualifiedErrorId)"
                                    } else { "$_" }
                                }) -join "`n"
                                if ($mwStderr.Length -gt 4000) {
                                    $mwStderr = $mwStderr.Substring($mwStderr.Length - 4000)
                                }
                            }
                            $dur = [int]([Math]::Max(0, ($h.EndExecutionTime - $h.StartExecutionTime).TotalSeconds))
                            # Fire-and-forget in a hidden process so the prompt
                            # stays snappy. mw-remember applies the per-directory
                            # capture gate (.mwignore / [capture.paths]) itself.
                            # We pass the whole command line as one argument;
                            # -- keeps mw-remember from parsing it as flags.
                            $mwArgs = @(
                                '--cwd', "$($PWD.Path)",
                                '--exit-code', "$code",
                                '--capture-kind', 'hook',
                                '--notes', "shell hook dur:${dur}s"
                            )
                            if ($mwStderr) { $mwArgs += @('--stderr', $mwStderr) }
                            $mwArgs += @('--', "$cmd")
                            $mwLine = ($mwArgs | ForEach-Object { & $global:__MW_QUOTE $_ }) -join ' '
                            Start-Process -FilePath $bin -WindowStyle Hidden `
                                -ArgumentList $mwLine -ErrorAction SilentlyContinue | Out-Null
                        }
                    }
                }
            }
        } catch {
            # Never let a hiccup — locked DB, missing binary — break the prompt.
        }

        # Restore the user's exit state, then hand off to their prompt.
        # $LASTEXITCODE is what scripts and the visible exit code read, so we
        # always put it back verbatim.
        # ponytail: $? is read-only and can't be re-set; after the prompt
        # redraw it reads $true, which is the normal post-prompt state. If a
        # user's prompt logic depends on the previous command's $?, they read
        # $LASTEXITCODE (restored above) instead.
        $global:LASTEXITCODE = $mwLastExit
        $mwPrompt = & $global:__MW_ORIG_PROMPT
        # Mark where the next command's errors start, after anything this
        # hook or the user's prompt added to $Error.
        $global:__MW_ERROR_MARK = $(if ($global:Error.Count) { $global:Error[0] } else { $null })
        $global:__MW_PREV_EXIT = $mwLastExit
        $global:LASTEXITCODE = $mwLastExit
        $mwPrompt
    }
}
