#!/usr/bin/env python3
"""Check shipped integration examples offline using Python's standard library."""

import json
from pathlib import Path
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[1]
INTEGRATIONS = ROOT / "integrations"

# YAML, JSON5, Lua, and Python examples are intentionally excluded:
# the Python standard library does not provide parsers for them.

NON_MCP_CONFIGS = {
    # Capture hooks run mw-remember, not the MCP server.
    "codewhale/capture-plugin/hooks.toml",
    # Plugin metadata describes the capture plugin, not an MCP server.
    "codewhale/capture-plugin/plugin.json",
    # Plugin metadata points to separate MCP configuration and commands.
    "codewhale/plugin/plugin.json",
    # Kiro hooks use mw-remember for pre/post-command recording.
    "kiro/hooks/memorywhale.json",
}

# Codewhale uses a shell launcher that validates its data directory before
# executing mw-mcp, so its MCP config intentionally names "sh" as the command.
CODEWHALE_MCP_CONFIG = "codewhale/plugin/mcp.json"


def contains_mw_mcp_command(value):
    """Find a command whose executable basename is mw-mcp at any depth."""
    if isinstance(value, dict):
        for key, child in value.items():
            if (key == "command" and isinstance(child, str)
                    and Path(child).name == "mw-mcp"):
                return True
            if contains_mw_mcp_command(child):
                return True
    elif isinstance(value, list):
        return any(contains_mw_mcp_command(child) for child in value)
    return False


def parse_config(path):
    if path.suffix == ".json":
        return json.loads(path.read_text(encoding="utf-8"))
    with path.open("rb") as stream:
        return tomllib.load(stream)


class IntegrationConfigs(unittest.TestCase):
    def test_recursive_command_detection(self):
        self.assertTrue(contains_mw_mcp_command({
            "servers": [{"nested": {"command": "/usr/local/bin/mw-mcp"}}]
        }))
        self.assertFalse(contains_mw_mcp_command({
            "command": "mw-remember", "args": ["mw-mcp"]
        }))
        self.assertFalse(contains_mw_mcp_command({
            "description": "Run mw-mcp"
        }))

    def test_all_shipped_json_and_toml_configs(self):
        configs = sorted(
            path for path in INTEGRATIONS.rglob("*")
            if path.is_file() and path.suffix in {".json", ".toml"}
        )
        self.assertTrue(configs, "No integration config files found")

        present = {path.relative_to(INTEGRATIONS).as_posix() for path in configs}
        self.assertFalse(
            NON_MCP_CONFIGS - present,
            "Documented exclusions no longer exist"
        )

        for path in configs:
            relative = path.relative_to(INTEGRATIONS).as_posix()
            with self.subTest(config=relative):
                try:
                    data = parse_config(path)
                except (ValueError, UnicodeError) as exc:
                    self.fail(f"{relative}: invalid configuration: {exc}")

                if relative in NON_MCP_CONFIGS:
                    continue

                if relative == CODEWHALE_MCP_CONFIG:
                    self.assertEqual(data["mcpServers"]["memory"]["command"], "sh")
                    self.assertEqual(
                        data["mcpServers"]["memory"]["args"],
                        ["scripts/mcp.sh"]
                    )
                    launcher = path.parent / "scripts/mcp.sh"
                    self.assertTrue(
                        launcher.is_file(),
                        f"{relative}: missing MCP launcher {launcher}"
                    )
                    self.assertRegex(
                        launcher.read_text(encoding="utf-8"),
                        r"(?m)^\s*exec\s+mw-mcp(?:\s|$)",
                        f"{relative}: launcher must execute mw-mcp"
                    )
                    continue

                self.assertTrue(
                    contains_mw_mcp_command(data),
                    f"{relative}: no command invoking mw-mcp"
                )


if __name__ == "__main__":
    unittest.main()
