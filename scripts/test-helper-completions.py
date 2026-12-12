#!/usr/bin/env python3
"""Check each helper's long flags against its bash, zsh, and fish completions.

Read the Rust string literals directly so no build or shell is required.
Run: python3 scripts/test-helper-completions.py
"""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "crates" / "mw-cli" / "src" / "bin"
COMPLETIONS = ROOT / "linux" / "completions"
HELPERS = (
    "mw-run",
    "mw-remember",
    "mw-serve",
    "mw-view",
    "mw-screenshot",
    "mw-recover",
)
NOT_COMPLETED = {
    ("mw-remember", "--exit"): "alias for --exit-code, the spelling shown by --help",
}


def helper_flags(name):
    text = (BIN / f"{name}.rs").read_text(encoding="utf8")
    return set(re.findall(r'"(--[a-z-]+)"', text))


def bash_flags(name, text):
    function = "_" + name.replace("-", "_") + "_complete"
    body = text.partition(f"{function}() {{")[2].partition("\n}")[0]
    # Count only offered words, not case labels that handle the previous word.
    # mw-view builds its compgen list in a local choices variable.
    lists = re.findall(
        r'^[^#\n]*?(?:compgen -W |local choices=)"([^"]*)"', body, re.MULTILINE
    )
    return {word for words in lists for word in words.split() if word.startswith("--")}


def zsh_flags(name, text):
    body = text.partition(f"{name})")[2].partition(";;")[0]
    # Match --flag[description] and {-f,--flag}, ignoring exclusions in (...).
    return set(re.findall(r"^\s*'[^\n]*?(--[a-z-]+)(?=\[|\})", body, re.MULTILINE))


def fish_flags(name, text):
    return {
        "--" + flag
        for line in text.splitlines()
        if line.startswith(f"complete -c {name} ")
        for flag in re.findall(r" -l ([a-z-]+)(?=\s|$)", line)
    }


class HelperCompletions(unittest.TestCase):
    def test_exclusions_still_exist(self):
        for name, flag in NOT_COMPLETED:
            self.assertIn(
                flag, helper_flags(name), f"{name}: drop stale exclusion for {flag}"
            )

    def test_long_flags(self):
        for name in HELPERS:
            flags = helper_flags(name)
            self.assertTrue(flags, f"{name}.rs: no long flags found")
            for filename, extract in (
                ("mw-extra.bash", bash_flags),
                ("_mw-extra", zsh_flags),
                (f"{name}.fish", fish_flags),
            ):
                text = (COMPLETIONS / filename).read_text(encoding="utf8")
                offered = extract(name, text)
                for flag in sorted(flags):
                    if (name, flag) in NOT_COMPLETED:
                        continue
                    with self.subTest(program=name, file=filename, flag=flag):
                        self.assertIn(
                            flag, offered, f"{filename}: missing {name} {flag}"
                        )


if __name__ == "__main__":
    unittest.main()
