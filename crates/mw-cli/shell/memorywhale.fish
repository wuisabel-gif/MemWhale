# MemoryWhale lightweight capture hook (fish).
# Managed by `mw hooks install` / `mw hooks uninstall`.
# Records command, cwd, exit code and duration — never output.
# Toggle off for one shell:   set -x MW_HOOK_OFF 1

status is-interactive; or exit 0
set -q __mw_hook_loaded; and exit 0
set -g __mw_hook_loaded 1

# Ctrl-X then M: pick a remembered command and put it on the command line.
function __mw_pick
    # Read the terminal by its own name: on macOS a program cannot wait for
    # input on /dev/tty.
    set -l tty (tty 2>/dev/null); test -c "$tty"; or set tty /dev/tty
    set -l picked (mw tui --pick <$tty)
    test -n "$picked"; and commandline -r -- "$picked"
    commandline -f repaint
end
bind ctrl-x,m __mw_pick 2>/dev/null; or bind \cxm __mw_pick 2>/dev/null

function __mw_postexec --on-event fish_postexec
    set -l code $status              # capture first: nothing above may run
    set -q MW_HOOK_OFF; and return $code
    set -q MW_RECORDING; and return $code   # inside a full `mw` capture session
    test -n "$argv[1]"; or return $code
    string match -q 'mw-remember*' -- "$argv[1]"; and return $code
    set -l bin (command -v mw-remember 2>/dev/null)
    if test -z "$bin"; and test -x "$HOME/.local/bin/mw-remember"
        set bin "$HOME/.local/bin/mw-remember"
    end
    test -x "$bin"; or return $code
    # mw-remember applies the per-directory capture gate itself.
    fish -c "$bin --cwd '$PWD' --exit-code $code --capture-kind hook --notes 'shell hook dur:'(math -s0 $CMD_DURATION/1000)'s' -- $argv[1] >/dev/null 2>&1 &" >/dev/null 2>&1
    return $code
end
