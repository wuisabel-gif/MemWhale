#!/usr/bin/env python3
"""Offline asset checks; does not install or run Kiro or a model."""
import json
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
GUIDE = ROOT / 'integrations/kiro'


class KiroAssets(unittest.TestCase):
    def test_guide_uses_required_sections(self):
        sections = [line for line in (GUIDE / 'README.md').read_text().splitlines() if line.startswith('## ')]
        self.assertEqual(sections, ['## Status', '## Requirements', '## Setup', '## Verify',
                                   '## Available capabilities', '## Example prompt',
                                   '## Troubleshooting', '## Uninstall'])

    def test_hooks_file_calls_both_mw_remember_hooks(self):
        data = json.loads((GUIDE / 'hooks/memorywhale.json').read_text())
        hooks = data.get('hooks', [])
        commands = {h.get('trigger'): h.get('action', {}).get('command') for h in hooks}
        self.assertEqual(commands.get('PreToolUse'), 'mw-remember --before-hook kiro')
        self.assertEqual(commands.get('PostToolUse'), 'mw-remember --from-hook kiro')

    def test_mcp_example_starts_mw_mcp(self):
        data = json.loads((GUIDE / 'mcp.example.json').read_text())
        server = data['mcpServers']['memorywhale']
        command = server['command']
        self.assertTrue(Path(command).is_absolute())
        self.assertEqual(Path(command).name, 'mw-mcp')
        self.assertEqual(server['args'], [])

    def test_guide_install_command_names_shipped_hooks_file(self):
        guide = (GUIDE / 'README.md').read_text()
        sources = re.findall(r'\bcp /path/to/MemWhale/(\S+) ~/\.kiro/hooks/', guide)
        self.assertEqual(sources, ['integrations/kiro/hooks/memorywhale.json'])
        self.assertTrue((ROOT / sources[0]).is_file())


if __name__ == '__main__':
    unittest.main()
