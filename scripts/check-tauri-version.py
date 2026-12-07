#!/usr/bin/env python3
"""Verify @tauri-apps/api (package-lock.json) and tauri (Cargo.lock) share major.minor."""
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]


def npm_tauri_api_version(root: Path) -> str:
    lock = json.loads((root / 'package-lock.json').read_text(encoding='utf-8'))
    entry = lock.get('packages', {}).get('node_modules/@tauri-apps/api')
    if not isinstance(entry, dict) or not entry.get('version'):
        raise RuntimeError('package-lock.json is missing packages["node_modules/@tauri-apps/api"].version')
    return str(entry['version'])


def cargo_tauri_version(root: Path) -> str:
    text = (root / 'Cargo.lock').read_text(encoding='utf-8')
    in_tauri = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped == '[[package]]':
            in_tauri = False
            continue
        if stripped == 'name = "tauri"':
            in_tauri = True
            continue
        if in_tauri and stripped.startswith('version = '):
            match = re.fullmatch(r'version\s*=\s*"([^"]+)"', stripped)
            if match:
                return match.group(1)
    raise RuntimeError('Cargo.lock is missing package "tauri" with a version')


def major_minor(version: str) -> tuple[int, int]:
    parts = version.split('+', 1)[0].split('-', 1)[0].split('.')
    if len(parts) < 2:
        raise ValueError(f'unexpected version format: {version!r}')
    return int(parts[0]), int(parts[1])


def check_root(root: Path = ROOT) -> tuple[str, str]:
    npm_ver = npm_tauri_api_version(root)
    rust_ver = cargo_tauri_version(root)
    if major_minor(npm_ver) != major_minor(rust_ver):
        raise RuntimeError(
            f'Tauri major.minor mismatch: @tauri-apps/api in package-lock.json is {npm_ver}, '
            f'but tauri in Cargo.lock is {rust_ver}. Update the lagging side (package-lock.json '
            f'or Cargo.lock) so both share the same major.minor version before merging.'
        )
    return npm_ver, rust_ver


def main() -> int:
    try:
        npm_ver, rust_ver = check_root(ROOT)
    except Exception as exc:
        print(f'error: {exc}', file=sys.stderr)
        return 1
    print(f'Tauri packages aligned: @tauri-apps/api={npm_ver}, tauri={rust_ver}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
