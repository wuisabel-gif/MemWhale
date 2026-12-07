#!/usr/bin/env python3
"""Offline structure checks for every top-level client integration guide."""
from pathlib import Path
import unittest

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


class IntegrationGuides(unittest.TestCase):
    def test_every_integration_folder_has_a_readme(self):
        folders = sorted(path for path in INTEGRATIONS.iterdir() if path.is_dir())
        self.assertTrue(folders, 'No integration folders found')
        for folder in folders:
            with self.subTest(guide=folder.name):
                self.assertTrue((folder / 'README.md').is_file(),
                                f'{folder.name} is missing README.md')

    def test_every_guide_uses_required_sections_in_order(self):
        guides = sorted(INTEGRATIONS.glob('*/README.md'))
        self.assertTrue(guides, 'No integration guides found')
        for guide in guides:
            with self.subTest(guide=guide.parent.name):
                sections = [line for line in guide.read_text(encoding='utf-8').splitlines()
                            if line.startswith('## ')]
                self.assertEqual(sections, REQUIRED_SECTIONS,
                                 f'{guide.parent.name} must use the eight required sections in order')


if __name__ == '__main__':
    unittest.main()
