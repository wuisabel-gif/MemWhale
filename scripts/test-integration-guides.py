#!/usr/bin/env python3
"""Offline check: every integration guide keeps the eight required sections."""
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INTEGRATIONS = ROOT / 'integrations'

REQUIRED_SECTIONS = [
    '## Status',
    '## Requirements',
    '## Setup',
    '## Verify',
    '## Available capabilities',
    '## Example prompt',
    '## Troubleshooting',
    '## Uninstall',
]


def guides() -> list[Path]:
    """Every integration folder that should hold a README.md."""
    return sorted(p for p in INTEGRATIONS.iterdir() if p.is_dir() and p.name != '__pycache__')


class IntegrationGuideStructure(unittest.TestCase):
    def test_every_integration_folder_has_a_readme(self):
        missing = [p.name for p in guides() if not (p / 'README.md').is_file()]
        self.assertEqual(missing, [], f"integrations without README.md: {missing}")

    def test_every_guide_has_the_eight_sections_in_order(self):
        for guide in guides():
            with self.subTest(guide=guide.name):
                readme = guide / 'README.md'
                if not readme.is_file():
                    continue
                sections = [
                    line.strip() for line in readme.read_text(encoding='utf-8').splitlines()
                    if line.strip().startswith('## ')
                ]
                self.assertEqual(
                    sections,
                    REQUIRED_SECTIONS,
                    f"{guide.name}/README.md must list exactly the eight required sections in order",
                )


if __name__ == '__main__':
    unittest.main()
