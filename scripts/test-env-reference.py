"""Check that the environment variable reference covers Rust string literals.

Run: python3 scripts/test-env-reference.py
"""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CRATES = ROOT / "crates"
REFERENCE = ROOT / "docs" / "reference" / "environment-variables.md"
NAME = r"(?:MEMORYWHALE|MW)_[A-Z0-9_]+"
LITERAL = re.compile(rf'"({NAME})"')

# Ignore markers only in the tests that use them, so a real setting with
# the same name elsewhere would still need documentation.
TEST_MARKERS = {
    "mw-cli/tests/codewhale_capture.rs": {
        "MW_CODEWHALE_CAPTURE",  # Search for the fixture's captured printf command.
    },
    "mw-cli/tests/rho_210_compatibility.rs": {
        "MW_RHO210",  # Search prefix shared by the Rho 2.10 fixtures.
        "MW_RHO210_DENIED",  # Expected search hit for a denied command.
        "MW_RHO210_UNSAVED",  # Expected search hit for an unsaved command.
    },
    "mw-cli/tests/windows_sessions.rs": {
        "MW_MARK_1",  # Output of echo MW_MARK_%MW_RECORDING% inside a session.
    },
}


def environment_names() -> set:
    names = set()
    for path in CRATES.rglob("*.rs"):
        literals = set(LITERAL.findall(path.read_text(encoding="utf8")))
        markers = TEST_MARKERS.get(path.relative_to(CRATES).as_posix(), set())
        names.update(literals - markers)
    return names


class EnvironmentReference(unittest.TestCase):
    def test_exclusions_still_exist(self):
        for relative_path, markers in TEST_MARKERS.items():
            path = CRATES / relative_path
            self.assertTrue(
                path.is_file(),
                f"{relative_path}: drop stale exclusion for "
                f"{', '.join(sorted(markers))}; file does not exist",
            )
            literals = set(LITERAL.findall(path.read_text(encoding="utf8")))
            for marker in sorted(markers):
                with self.subTest(file=relative_path, marker=marker):
                    self.assertIn(
                        marker,
                        literals,
                        f"{relative_path}: drop stale exclusion for {marker}",
                    )

    def test_reference_lists_every_variable(self):
        names = environment_names()
        self.assertTrue(names, "No environment variable literals found under crates/")
        reference = REFERENCE.read_text(encoding="utf8")
        documented = set(re.findall(rf"\b{NAME}\b", reference))
        missing = sorted(names - documented)
        if missing:
            self.fail(f"Missing from {REFERENCE.name}: {', '.join(missing)}")


if __name__ == "__main__":
    unittest.main()
