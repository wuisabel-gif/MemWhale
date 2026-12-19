#!/usr/bin/env python3
"""Offline asset checks; does not install or run Pi or a model."""
import ast
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
GUIDE = ROOT / 'integrations/pi'


class PiAssets(unittest.TestCase):
    def test_guide_uses_required_sections(self):
        sections = [line for line in (GUIDE / 'README.md').read_text().splitlines() if line.startswith('## ')]
        self.assertEqual(sections, ['## Status', '## Requirements', '## Setup', '## Verify',
                                   '## Available capabilities', '## Example prompt',
                                   '## Troubleshooting', '## Uninstall'])

    def test_verifier_syntax(self):
        ast.parse((ROOT / 'scripts/verify-pi.py').read_text())

    def test_extension_calls_both_hooks_and_handles_both_tool_events(self):
        extension = (GUIDE / 'extension/memorywhale.ts').read_text()
        self.assertIn('["--before-hook", "pi"]', extension)
        self.assertIn('["--from-hook", "pi"]', extension)
        self.assertIn('pi.on("tool_call"', extension)
        self.assertIn('pi.on("tool_result"', extension)

    def test_guide_install_command_names_the_shipped_extension(self):
        guide = (GUIDE / 'README.md').read_text()
        sources = re.findall(r'\bcp /path/to/MemWhale/(\S+) ~/\.pi/agent/extensions/', guide)
        self.assertEqual(sources, ['integrations/pi/extension/memorywhale.ts'])
        self.assertTrue((ROOT / sources[0]).is_file())

    def test_embedded_extension_matches_shipped_source(self):
        shipped = (GUIDE / 'extension/memorywhale.ts').read_text(encoding='utf-8')
        embedded = (ROOT / 'crates/mw-cli/integrate/pi/memorywhale.ts').read_text(encoding='utf-8')
        self.assertEqual(embedded, shipped)


if __name__ == '__main__':
    unittest.main()
