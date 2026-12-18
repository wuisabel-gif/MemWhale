#!/usr/bin/env python3
"""Check every command in `mw --help` is completable in all four shells.

The bash, zsh, fish, and PowerShell completion files each carry their own command list,
kept in step by hand: eight commands went without completion for several
releases before anyone noticed (#648). This reads the command names straight
out of the usage text in crates/mw-cli/src/bin/mw.rs - no build, no run -
and asserts each one appears as a top-level command in every file.

Run: python3 scripts/test-completion-commands.py
"""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HELP_RS = ROOT / "crates" / "mw-cli" / "src" / "bin" / "mw.rs"
COMPLETIONS = {
    "powershell": ROOT / "crates" / "mw-cli" / "shell" / "mw-completion.ps1",
    "bash": ROOT / "linux" / "completions" / "mw.bash",
    "zsh": ROOT / "linux" / "completions" / "_mw",
    "fish": ROOT / "linux" / "completions" / "mw.fish",
}

# Usage-text commands that are deliberately not completed anywhere:
#
# - hint: the Delphin integration calls it directly to show one line for a
#   pasted error; a person reaches it through Delphin, not the keyboard.
# - turns: stdin plumbing that records JSON-line conversation turns; there is
#   nothing useful to complete after it.
NOT_COMPLETED = {
    "hint": "used by the Delphin integration; a person reaches it through Delphin",
    "turns": "stdin plumbing for JSON-line conversation capture",
}

# One line of print_help per command: "mw <name> ..." (the whole help block is
# a Rust string literal, so the lines arrive with \n\ continuations).
HELP_LINE = re.compile(r"^\s*mw ([a-z][a-z0-9-]*)", re.MULTILINE)


def help_commands() -> set:
    text = HELP_RS.read_text(encoding="utf8")
    start = text.index("mw [--notes <text>]")
    end = text.index("Raw transcript:")
    block = text[start:end]
    return set(HELP_LINE.findall(block))


def bash_top_level_words() -> set:
    # The first COMPREPLY in _mw_complete completes COMP_CWORD == 1: the
    # top-level command list, one whitespace-separated word list.
    text = COMPLETIONS["bash"].read_text(encoding="utf8")
    start = text.index('if [ "$COMP_CWORD" -eq 1 ]')
    block = text[start:text.index("return", start)]
    return set(re.findall(r"[a-z][a-z0-9-]+", block))


def zsh_top_level_names() -> set:
    # subcmds=( 'name:description' ... )
    text = COMPLETIONS["zsh"].read_text(encoding="utf8")
    return set(re.findall(r"'([a-z][a-z0-9-]*):", text))


def fish_top_level_names() -> set:
    # complete -c mw ... -a <name> -d '...' at subcommand depth.
    text = COMPLETIONS["fish"].read_text(encoding="utf8")
    return set(re.findall(r"-a ([a-z][a-z0-9-]*)\b", text))


class CompletionCommandsMatchHelp(unittest.TestCase):
    def setUp(self):
        self.help_names = sorted(help_commands() - set(NOT_COMPLETED))
        # The usage block documents 40+ commands; a much smaller number means
        # the extraction regex drifted and the test is checking nothing.
        self.assertGreater(len(self.help_names), 40)

    def test_excluded_names_come_from_the_help_text(self):
        # An exclusion that stopped being a command would hide the reason.
        for name in NOT_COMPLETED:
            self.assertIn(name, help_commands(), f"{name} left the usage text; drop its exclusion")

    def test_bash_lists_every_command(self):
        words = bash_top_level_words()
        for name in self.help_names:
            self.assertIn(name, words, f"mw.bash: no top-level completion for {name}")

    def test_zsh_lists_every_command(self):
        names = zsh_top_level_names()
        for name in self.help_names:
            self.assertIn(name, names, f"_mw: no top-level completion for {name}")

    def test_powershell_lists_every_command(self):
        text = COMPLETIONS["powershell"].read_text(encoding="utf8")
        start = text.index("$commands = @'") + len("$commands = @'")
        names = set(text[start:text.index("'@", start)].split())
        self.assertFalse(set(self.help_names) - names, "missing PowerShell commands")

    def test_fish_lists_every_command(self):
        names = fish_top_level_names()
        for name in self.help_names:
            self.assertIn(name, names, f"mw.fish: no top-level completion for {name}")

    def test_fish_recap_date_options_exclude_each_other(self):
        # `mw recap` accepts only one of --yesterday / --week. Each date option
        # must be offered only while neither has been typed yet.
        text = COMPLETIONS["fish"].read_text(encoding="utf8")
        guard = "not __fish_seen_argument -l yesterday -l week"
        for option in ("yesterday", "week"):
            lines = [
                line for line in text.splitlines()
                if "__fish_seen_subcommand_from recap" in line and f" -l {option} -d " in line
            ]
            self.assertEqual(len(lines), 1, f"mw.fish: expected one recap --{option} rule")
            self.assertIn(guard, lines[0], f"mw.fish: recap --{option} still offered after a date option")

    def test_onboard_json_completion_in_all_four_shells(self):
        bash_text = COMPLETIONS["bash"].read_text(encoding="utf8")
        self.assertRegex(bash_text, r"recap\|health\|preview\|onboard\)")
        self.assertIn('health|onboard) options="--json" ;;', bash_text)

        zsh_text = COMPLETIONS["zsh"].read_text(encoding="utf8")
        self.assertRegex(zsh_text, r"onboard\)\s+_arguments\s+'--json\[")

        fish_text = COMPLETIONS["fish"].read_text(encoding="utf8")
        fish_lines = [
            line for line in fish_text.splitlines()
            if "__fish_seen_subcommand_from onboard" in line and " -l json " in line
        ]
        self.assertEqual(len(fish_lines), 1, "mw.fish: expected one onboard --json rule")
        self.assertIn("not __fish_seen_argument -l json", fish_lines[0])

        ps_text = COMPLETIONS["powershell"].read_text(encoding="utf8")
        self.assertRegex(ps_text, r"'onboard'\s+\{\s+'--json'\s+\}")


if __name__ == "__main__":
    unittest.main()
