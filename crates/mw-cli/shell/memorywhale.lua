-- MemoryWhale lightweight capture hook (cmd.exe, through Clink).
--
-- Records every interactive command: the command line, working directory,
-- exit code and duration, into the local MemoryWhale database. It never
-- captures output. Everything stays local and is never uploaded.
--
-- Managed by `mw hooks install cmd` / `mw hooks uninstall cmd`.
--
-- Toggle off for one session:   set MW_HOOK_OFF=1
--
-- Why Clink: cmd.exe itself has no prompt callback. PROMPT is a fixed format
-- string and doskey macros only fire for the words they define, so neither
-- sees every command. Clink replaces cmd's line editor and raises an event
-- when a line is entered (onendedit) and when the next prompt starts
-- (onbeginedit), and it reads %ERRORLEVEL% before that next prompt.

if not clink or not clink.onbeginedit or not clink.onendedit or not os.geterrorlevel then
    return
end

local pending_line = nil
local started_at = 0

local function find_remember()
    for dir in (os.getenv("PATH") or ""):gmatch("[^;]+") do
        local candidate = dir:gsub('"', "") .. "\\mw-remember.exe"
        if os.isfile(candidate) then
            return candidate
        end
    end
    -- The mw-remember that sat next to `mw` at install time.
    if mw_installed_remember and os.isfile(mw_installed_remember) then
        return mw_installed_remember
    end
    return nil
end

local function is_set(name)
    local value = os.getenv(name)
    return value ~= nil and value ~= ""
end

local function record(line, code, seconds)
    -- MW_RECORDING = inside a full `mw` capture session (double-capture guard).
    -- MW_HOOK_OFF = the user turned the hook off for this shell.
    if is_set("MW_HOOK_OFF") or is_set("MW_RECORDING") then
        return
    end
    if line:match("^%s*$") or line:match("^%s*mw%-remember") then
        return
    end
    local bin = find_remember()
    if not bin then
        return
    end
    -- The command line travels in an environment variable, never through
    -- cmd.exe parsing, so quotes, %, ^, & and | in it arrive exactly as typed.
    -- The folder is the inherited current directory, as in the other shells.
    -- `start /b` returns at once so the prompt stays snappy; mw-remember applies
    -- the per-directory capture gate (.mwignore / [capture.paths]) itself.
    local prev_noautorun = os.getenv("CLINK_NOAUTORUN")
    os.setenv("MW_HOOK_COMMAND_LINE", line)
    -- The helper cmd.exe that os.execute starts must not inject Clink again.
    os.setenv("CLINK_NOAUTORUN", "1")
    os.execute(string.format(
        'start "" /b "%s" --exit-code %d --capture-kind hook --notes "shell hook dur:%ds" --command-from-env MW_HOOK_COMMAND_LINE >nul 2>&1',
        bin, code, seconds))
    os.setenv("MW_HOOK_COMMAND_LINE", nil)
    os.setenv("CLINK_NOAUTORUN", prev_noautorun)
end

clink.onendedit(function(line)
    pending_line = line
    started_at = os.time()
end)

clink.onbeginedit(function()
    local line = pending_line
    pending_line = nil
    if not line then
        return
    end
    -- Read the exit code first, before anything else can run a command.
    local code = os.geterrorlevel()
    pcall(record, line, code, math.max(0, os.time() - started_at))
end)
