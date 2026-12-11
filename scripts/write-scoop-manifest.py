#!/usr/bin/env python3
"""Write the Scoop manifest for a published Windows release.

Usage: python3 scripts/write-scoop-manifest.py <version> <sha256> [output]

The repository doubles as a Scoop bucket (`bucket/memorywhale.json`), so
`scoop bucket add memorywhale https://github.com/wuisabel-gif/MemWhale` then
`scoop install memorywhale` installs the release zip for the current user,
without admin rights. The release workflow runs this with the zip's real
checksum after the release is published.
"""

import json
from pathlib import Path
import re
import sys

REPO = "https://github.com/wuisabel-gif/MemWhale"
TARGET = "x86_64-pc-windows-msvc"
BINARIES = (
    "mw", "mw-remember", "mw-serve", "mw-view", "mw-recover", "mw-run",
    "mw-screenshot", "mw-mcp",
)


def manifest(version, sha256):
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise SystemExit(f"not a release version: {version!r}")
    if not re.fullmatch(r"[0-9a-f]{64}", sha256):
        raise SystemExit(f"not a lowercase sha256: {sha256!r}")

    def archive(v):
        return f"memorywhale-{v}-{TARGET}"

    return {
        "version": version,
        "description": "Local-first terminal memory: record commands, output and "
        "sessions into local SQLite and recall them. Nothing is uploaded.",
        "homepage": REPO,
        "license": "MIT",
        "architecture": {
            "64bit": {
                "url": f"{REPO}/releases/download/v{version}/{archive(version)}.zip",
                "hash": sha256,
                "extract_dir": archive(version),
            }
        },
        "bin": [f"bin\\{name}.exe" for name in BINARIES],
        "checkver": "github",
        "autoupdate": {
            "architecture": {
                "64bit": {
                    "url": f"{REPO}/releases/download/v$version/{archive('$version')}.zip",
                    "extract_dir": archive("$version"),
                    "hash": {"url": "$url.sha256"},
                }
            }
        },
    }


def main():
    if len(sys.argv) not in (3, 4):
        raise SystemExit(__doc__)
    out = Path(sys.argv[3] if len(sys.argv) == 4 else "bucket/memorywhale.json")
    out.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(manifest(sys.argv[1], sys.argv[2]), indent=4) + "\n"
    out.write_text(text, encoding="utf-8", newline="\n")
    print(f"wrote {out} for {sys.argv[1]}")


if __name__ == "__main__":
    main()
