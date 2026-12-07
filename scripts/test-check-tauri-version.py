#!/usr/bin/env python3
"""Offline Tauri lockstep checks using temporary lockfiles only."""
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    'memorywhale_check_tauri_version', ROOT / 'scripts/check-tauri-version.py'
)
tauri = importlib.util.module_from_spec(spec)
_write_bytecode = sys.dont_write_bytecode
sys.dont_write_bytecode = True
try:
    spec.loader.exec_module(tauri)
finally:
    sys.dont_write_bytecode = _write_bytecode


class TauriVersionCheck(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)

    def write_locks(self, npm='2.13.1', rust='2.13.0'):
        packages = {} if npm is None else {
            'node_modules/@tauri-apps/api': {'version': npm},
        }
        (self.root / 'package-lock.json').write_text(
            json.dumps({'lockfileVersion': 3, 'packages': packages}), encoding='utf-8'
        )
        cargo = 'version = 4\n\n[[package]]\nname = "tauri-build"\nversion = "2.13.0"\n'
        if rust is not None:
            cargo += f'\n[[package]]\nname = "tauri"\nversion = "{rust}"\n'
        (self.root / 'Cargo.lock').write_text(cargo, encoding='utf-8')

    def test_different_patch_versions_are_compatible(self):
        self.write_locks()
        self.assertEqual(tauri.check_root(self.root), ('2.13.1', '2.13.0'))

    def test_minor_mismatch_reports_both_versions(self):
        self.write_locks(npm='2.13.1', rust='2.12.9')
        with self.assertRaises(RuntimeError) as raised:
            tauri.check_root(self.root)
        message = str(raised.exception)
        self.assertIn('@tauri-apps/api', message)
        self.assertIn('2.13.1', message)
        self.assertIn('tauri in Cargo.lock', message)
        self.assertIn('2.12.9', message)

    def test_major_mismatch_is_rejected(self):
        self.write_locks(npm='2.13.1', rust='3.13.0')
        with self.assertRaisesRegex(RuntimeError, 'Tauri major.minor mismatch'):
            tauri.check_root(self.root)

    def test_missing_npm_api_entry_is_rejected(self):
        self.write_locks(npm=None)
        with self.assertRaisesRegex(RuntimeError, r'package-lock\.json is missing.*@tauri-apps/api'):
            tauri.check_root(self.root)

    def test_tauri_build_alone_does_not_count_as_tauri(self):
        self.write_locks(rust=None)
        with self.assertRaisesRegex(RuntimeError, 'Cargo.lock is missing package "tauri"'):
            tauri.check_root(self.root)

    def test_no_cargo_packages_is_rejected(self):
        self.write_locks()
        (self.root / 'Cargo.lock').write_text('version = 4\n', encoding='utf-8')
        with self.assertRaisesRegex(RuntimeError, 'Cargo.lock is missing package "tauri"'):
            tauri.check_root(self.root)

    def test_suffixes_do_not_change_major_minor_compatibility(self):
        for npm, rust in (
            ('2.13.0-beta.1', '2.13.9'),
            ('2.13.9', '2.13.0-beta.1'),
            ('2.13.0+build.7', '2.13.1-beta.2+build.8'),
        ):
            with self.subTest(npm=npm, rust=rust):
                self.write_locks(npm=npm, rust=rust)
                self.assertEqual(tauri.check_root(self.root), (npm, rust))

    def test_suffix_does_not_hide_a_minor_mismatch(self):
        self.write_locks(npm='2.13.0-beta.1', rust='2.12.0-beta.1')
        with self.assertRaisesRegex(RuntimeError, 'Tauri major.minor mismatch'):
            tauri.check_root(self.root)


if __name__ == '__main__':
    unittest.main()
