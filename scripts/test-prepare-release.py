#!/usr/bin/env python3
"""Offline checks for the dates in scripts/prepare-release.py; touches no repository file."""
import datetime
import importlib.util
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('memorywhale_prepare_release', ROOT / 'scripts/prepare-release.py')
release = importlib.util.module_from_spec(spec)
# Don't leave a scripts/__pycache__ behind.
_write_bytecode = sys.dont_write_bytecode
sys.dont_write_bytecode = True
try:
    spec.loader.exec_module(release)
finally:
    sys.dont_write_bytecode = _write_bytecode

# Month names are written out here on purpose: they are the expected values.
EXPECTED_MONTHS = {
    'en': ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August',
           'September', 'October', 'November', 'December'],
    'fr': ['janvier', 'février', 'mars', 'avril', 'mai', 'juin', 'juillet', 'août',
           'septembre', 'octobre', 'novembre', 'décembre'],
    'de': ['Januar', 'Februar', 'März', 'April', 'Mai', 'Juni', 'Juli', 'August',
           'September', 'Oktober', 'November', 'Dezember'],
    'es': ['enero', 'febrero', 'marzo', 'abril', 'mayo', 'junio', 'julio', 'agosto',
           'septiembre', 'octubre', 'noviembre', 'diciembre'],
    'pt-BR': ['janeiro', 'fevereiro', 'março', 'abril', 'maio', 'junho', 'julho', 'agosto',
              'setembro', 'outubro', 'novembro', 'dezembro'],
    'ar': ['يناير', 'فبراير', 'مارس', 'أبريل', 'مايو', 'يونيو', 'يوليو', 'أغسطس',
           'سبتمبر', 'أكتوبر', 'نوفمبر', 'ديسمبر'],
}
CJK = ('zh-CN', 'zh-TW', 'ja', 'ko')

# date -> {locale: expected long date}
DATES = {
    datetime.date(2027, 1, 1): {
        'en': 'January 1, 2027', 'fr': '1er janvier 2027', 'de': '1. Januar 2027',
        'es': '1 de enero de 2027', 'pt-BR': '1 de janeiro de 2027', 'ar': '1 يناير 2027',
        'zh-CN': '2027 年 1 月 1 日', 'zh-TW': '2027 年 1 月 1 日', 'ja': '2027 年 1 月 1 日',
        'ko': '2027년 1월 1일',
    },
    datetime.date(2026, 3, 15): {
        'en': 'March 15, 2026', 'fr': '15 mars 2026', 'de': '15. März 2026',
        'es': '15 de marzo de 2026', 'pt-BR': '15 de março de 2026', 'ar': '15 مارس 2026',
        'zh-CN': '2026 年 3 月 15 日', 'zh-TW': '2026 年 3 月 15 日', 'ja': '2026 年 3 月 15 日',
        'ko': '2026년 3월 15일',
    },
    datetime.date(2026, 8, 2): {
        'en': 'August 2, 2026', 'fr': '2 août 2026', 'de': '2. August 2026',
        'es': '2 de agosto de 2026', 'pt-BR': '2 de agosto de 2026', 'ar': '2 أغسطس 2026',
        'zh-CN': '2026 年 8 月 2 日', 'zh-TW': '2026 年 8 月 2 日', 'ja': '2026 年 8 月 2 日',
        'ko': '2026년 8월 2일',
    },
    datetime.date(2026, 12, 31): {
        'en': 'December 31, 2026', 'fr': '31 décembre 2026', 'de': '31. Dezember 2026',
        'es': '31 de diciembre de 2026', 'pt-BR': '31 de dezembro de 2026', 'ar': '31 ديسمبر 2026',
        'zh-CN': '2026 年 12 月 31 日', 'zh-TW': '2026 年 12 月 31 日', 'ja': '2026 年 12 月 31 日',
        'ko': '2026년 12월 31일',
    },
}


class MonthNames(unittest.TestCase):
    def test_every_name_language_has_twelve_months(self):
        for locale, names in release.MONTHS.items():
            with self.subTest(locale=locale):
                self.assertEqual(len(names.split()), 12)

    def test_month_names_match_the_reference(self):
        self.assertEqual(set(release.MONTHS), set(EXPECTED_MONTHS))
        for locale, expected in EXPECTED_MONTHS.items():
            with self.subTest(locale=locale):
                self.assertEqual(release.MONTHS[locale].split(), expected)

    def test_every_release_locale_is_handled(self):
        self.assertEqual(set(release.LOCALES), set(release.MONTHS) | set(CJK))


class LongDate(unittest.TestCase):
    def test_dates_in_every_language(self):
        for day, expected in DATES.items():
            self.assertEqual(set(expected), set(release.LOCALES))
            for locale in release.LOCALES:
                with self.subTest(day=day.isoformat(), locale=locale):
                    self.assertEqual(release.long_date(day, locale), expected[locale])

    def test_only_the_first_of_the_month_is_1er_in_french(self):
        self.assertTrue(release.long_date(datetime.date(2027, 2, 1), 'fr').startswith('1er '))
        self.assertEqual(release.long_date(datetime.date(2027, 2, 2), 'fr'), '2 février 2027')
        self.assertEqual(release.long_date(datetime.date(2027, 2, 11), 'fr'), '11 février 2027')

    def test_every_month_is_named_in_each_language(self):
        for locale, names in EXPECTED_MONTHS.items():
            for month, name in enumerate(names, 1):
                with self.subTest(locale=locale, month=month):
                    self.assertIn(name, release.long_date(datetime.date(2026, month, 10), locale))

    def test_unknown_language_is_rejected(self):
        with self.assertRaises(KeyError):
            release.long_date(datetime.date(2026, 1, 1), 'xx')


if __name__ == '__main__':
    unittest.main()
