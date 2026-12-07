#!/usr/bin/env python3
"""Prepare a release branch: bump the product version everywhere it is written.

    python3 scripts/prepare-release.py 0.36.0 "Release Name" [--date 2026-12-05]
                                       [--site-copy copy.json]

Run it from a clean release branch. It edits files only; it never commits,
tags, pushes, or publishes. The old version and name are read from the tree.

What it changes:
  - the product version in the CLI and desktop crates, package.json,
    package-lock.json, tauri.conf.json, and the docs, site, and man pages
  - the release name and the release date, in each README's own language
  - SECURITY.md's support matrix
  - the "what's new" section of the website, when --site-copy is given
  - Cargo.lock, and the source checksum stamped in the translated READMEs
  - a skeleton docs/releases/<version>.md and CHANGELOG entry, if missing

It does not bump memorywhale-core; do that by hand when core changed.

--site-copy is a JSON file with one entry per site language:

    {"en": {"title": "...", "copy": "...",
            "cards": [["title", "body"], ["title", "body"], ["title", "body"]]},
     "ar": {...}, "de": {...}, "fr": {...}, "zh-CN": {...}, "zh-TW": {...},
     "ko": {...}, "ja": {...}, "es": {...}, "pt-BR": {...}}

"copy" is the paragraph without its last sentence: each language keeps its
existing closing sentence, the one that links to the release notes.
"""
import argparse
import datetime
import glob
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LOCALES = ['en', 'ar', 'de', 'fr', 'zh-CN', 'zh-TW', 'ko', 'ja', 'es', 'pt-BR']
# The separator before each language's closing "release notes" sentence.
SENTENCE_END = {'zh-CN': '。', 'zh-TW': '。', 'ja': '。'}
CARD_KEYS = ['connect', 'provenance', 'interface']
MONTHS = {
    'en': 'January February March April May June July August September October November December',
    'fr': 'janvier février mars avril mai juin juillet août septembre octobre novembre décembre',
    'de': 'Januar Februar März April Mai Juni Juli August September Oktober November Dezember',
    'es': 'enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre',
    'pt-BR': 'janeiro fevereiro março abril maio junho julho agosto setembro outubro novembro dezembro',
    'ar': 'يناير فبراير مارس أبريل مايو يونيو يوليو أغسطس سبتمبر أكتوبر نوفمبر ديسمبر',
}


def fail(message):
    sys.exit('prepare-release: ' + message)


def read(path):
    return (ROOT / path).read_text(encoding='utf-8')


def write(path, text):
    (ROOT / path).write_text(text, encoding='utf-8')


def long_date(day, locale):
    y, m, d = day.year, day.month, day.day
    if locale in ('zh-CN', 'zh-TW', 'ja'):
        return f'{y} 年 {m} 月 {d} 日'
    if locale == 'ko':
        return f'{y}년 {m}월 {d}일'
    month = MONTHS[locale].split()[m - 1]
    if locale == 'en':
        return f'{month} {d}, {y}'
    if locale == 'de':
        return f'{d}. {month} {y}'
    if locale in ('es', 'pt-BR'):
        return f'{d} de {month} de {y}'
    if locale == 'fr' and d == 1:
        return f'1er {month} {y}'
    return f'{d} {month} {y}'


def replace_once(path, pattern, replacement):
    text, count = re.subn(pattern, replacement, read(path), count=1, flags=re.M)
    if count != 1:
        fail(f'{path}: expected one match for {pattern}')
    write(path, text)


def bump_versions(old, new):
    quoted = re.escape(old)
    for manifest in ('crates/mw-cli/Cargo.toml', 'src-tauri/Cargo.toml'):
        replace_once(manifest, rf'^version = "{quoted}"', f'version = "{new}"')
    replace_once('package.json', rf'"version": "{quoted}"', f'"version": "{new}"')
    lock = json.loads(read('package-lock.json'))
    if lock['version'] != old or lock['packages']['']['version'] != old:
        fail('package-lock.json is not at ' + old)
    lines = read('package-lock.json').split('\n')
    changed = 0
    for i, line in enumerate(lines[:12]):  # the two root entries; never a dependency
        if line.strip() == f'"version": "{old}",':
            lines[i] = line.replace(old, new)
            changed += 1
    if changed != 2:
        fail('package-lock.json: expected two root version lines')
    write('package-lock.json', '\n'.join(lines))


def bump_text(old, new, old_name, new_name, day):
    files = ['crates/mw-cli/README.md', 'src-tauri/tauri.conf.json', 'docs/reference/api.md',
             'scripts/site-smoke.mjs', 'index.html', 'site-i18n.js', 'README.md',
             'linux/README.md', 'SECURITY.md']
    files += sorted(str(p.relative_to(ROOT)) for p in ROOT.glob('linux/man/*.1'))
    files += sorted(str(p.relative_to(ROOT)) for p in ROOT.glob('docs/i18n/README.*.md'))
    banner = re.compile(r'^(\*\*MemoryWhale ' + re.escape(new) + ': ' + re.escape(new_name)
                        + r' · ).*?([.。]?\*\*)$')
    man_header = re.compile(r'^(\.TH \S+ 1 )"\d{4}-\d{2}-\d{2}"')
    for path in files:
        name = Path(path).name
        locale = name[len('README.'):-len('.md')] if path.startswith('docs/i18n/') else 'en'
        out = []
        for line in read(path).split('\n'):
            if old in line or old_name in line:
                line = line.replace(old, new).replace(old_name, new_name)
                line = banner.sub(lambda m: m.group(1) + long_date(day, locale) + m.group(2), line)
                line = man_header.sub(lambda m: m.group(1) + f'"{day.isoformat()}"', line)
            out.append(line)
        write(path, '\n'.join(out))
    old_minor, new_minor = old.rsplit('.', 1)[0], new.rsplit('.', 1)[0]
    if old_minor != new_minor:
        replace_once('SECURITY.md', rf'^\| {re.escape(old_minor)}\.x \|', f'| {new_minor}.x |')


def site_copy(copy):
    missing = [l for l in LOCALES if l not in copy]
    if missing:
        fail('--site-copy is missing ' + ', '.join(missing))
    fields = {}
    for locale in LOCALES:
        entry = copy[locale]
        if len(entry.get('cards', [])) != 3:
            fail(f'--site-copy {locale}: needs exactly three cards')
        values = {'release.title': entry['title']}
        for key, (title, body) in zip(CARD_KEYS, entry['cards']):
            values[f'release.{key}Title'] = title
            values[f'release.{key}Body'] = body
        for key, value in list(values.items()) + [('release.copy', entry['copy'])]:
            if '"' in value:
                fail(f'--site-copy {locale} {key}: use <code> or typographic quotes, not "')
        fields[locale] = (values, entry['copy'])
    text = read('site-i18n.js')

    def entries(key):
        found = list(re.finditer(r'^(  "' + re.escape(key) + r'": )"((?:[^"\\]|\\.)*)"(,?)$', text, re.M))
        if len(found) != len(LOCALES):
            fail(f'site-i18n.js: expected {len(LOCALES)} entries for {key}, found {len(found)}')
        return list(zip(found, LOCALES))

    for key in fields['en'][0]:
        for match, locale in reversed(entries(key)):
            text = (text[:match.start()] + match.group(1) + '"' + fields[locale][0][key] + '"'
                    + match.group(3) + text[match.end():])
    english_tail = None
    for match, locale in reversed(entries('release.copy')):
        end = SENTENCE_END.get(locale, '. ')
        previous = match.group(2)
        cut = previous.rfind(end, 0, previous.index('<a href'))
        if cut <= 0:
            fail(f'site-i18n.js {locale}: cannot find the closing release-notes sentence')
        tail = previous[cut + len(end):]
        if locale == 'en':
            english_tail = tail
        text = (text[:match.start()] + match.group(1) + '"' + fields[locale][1] + end + tail + '"'
                + match.group(3) + text[match.end():])
    write('site-i18n.js', text)
    # index.html carries the English text for readers without JavaScript.
    html = read('index.html')
    english = dict(fields['en'][0])
    english['release.copy'] = fields['en'][1] + '. ' + english_tail.replace('\\"', '"')
    for key, value in english.items():
        html, count = re.subn(r'(data-i18n="' + re.escape(key) + r'">)(.*?)(</(?:h2|p|strong)>)',
                              lambda m: m.group(1) + value + m.group(3), html, count=1)
        if count != 1:
            fail('index.html: no element for ' + key)
    write('index.html', html)


def scaffold_notes(old, new, new_name, day):
    core = re.search(r'^version = "([^"]+)"', read('crates/memorywhale-core/Cargo.toml'), re.M).group(1)
    schema = re.search(r'LATEST_SCHEMA_VERSION[^=\n]*=\s*(\d+)', read('crates/mw-cli/src/lib.rs')).group(1)
    date = long_date(day, 'en')
    notes = Path('docs/releases') / f'{new}.md'
    created = []
    if not (ROOT / notes).exists():
        previous = read(f'docs/releases/{old}.md')
        start, end = previous.index('## Install or upgrade'), previous.index('## What changed')
        install = previous[start:end].replace(old, new)
        write(notes, f'# MemoryWhale {new} — {new_name}\n\n**Release date: {date}**\n\n'
              f'**Product: {new} · Rust core: {core} · SQLite schema: {schema}**\n\n'
              f'TODO: one paragraph on what this release is.\n\n{install}## What changed\n\nTODO\n\n'
              '## Tested\n\nTODO\n\n## Upgrade and compatibility\n\nTODO\n\n'
              '## What this release does not promise\n\nTODO\n\n'
              'See the [changelog](../../CHANGELOG.md) and the [documentation map](../README.md).\n')
        created.append(str(notes))
    changelog = read('CHANGELOG.md')
    if f'## [{new}]' not in changelog:
        at = changelog.index('## [')
        entry = (f'## [{new}] — {new_name} — {date}\n\n'
                 f'Product `{new}`; `memorywhale-core` `{core}`; SQLite schema `{schema}`.\n\n'
                 f'See [release notes](docs/releases/{new}.md).\n\nTODO\n\n')
        write('CHANGELOG.md', changelog[:at] + entry + changelog[at:])
        created.append('CHANGELOG.md entry')
    return created


def restamp_translations():
    digest = hashlib.sha256((ROOT / 'README.md').read_bytes()).hexdigest()
    for path in sorted(ROOT.glob('docs/i18n/README.*.md')):
        text, count = re.subn(r'(<!-- README-SOURCE-SHA256: )[0-9a-f]{64}( -->)',
                              lambda m: m.group(1) + digest + m.group(2),
                              path.read_text(encoding='utf-8'), count=1)
        if count != 1:
            fail(f'{path.name}: no README-SOURCE-SHA256 stamp')
        path.write_text(text, encoding='utf-8')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('version', help='the new product version, such as 0.36.0')
    parser.add_argument('name', help='the release name, such as "Who Said What"')
    parser.add_argument('--date', help='release date as YYYY-MM-DD (default: today)')
    parser.add_argument('--site-copy', type=Path, help='JSON file with the website text (see above)')
    args = parser.parse_args()
    new, new_name = args.version, args.name
    if not re.fullmatch(r'\d+\.\d+\.\d+', new):
        fail('the version must look like 0.36.0')
    day = datetime.date.fromisoformat(args.date) if args.date else datetime.date.today()
    old = re.search(r'^version = "([^"]+)"', read('crates/mw-cli/Cargo.toml'), re.M).group(1)
    if tuple(map(int, new.split('.'))) <= tuple(map(int, old.split('.'))):
        fail(f'{new} is not newer than the current {old}')
    heading = re.match(r'# MemoryWhale ' + re.escape(old) + r' — (.+)\n', read(f'docs/releases/{old}.md'))
    if not heading:
        fail(f'docs/releases/{old}.md does not start with the release heading')
    old_name = heading.group(1).strip()
    if old_name == new_name:
        fail('the release name is the same as the last one')
    copy = json.loads(args.site_copy.read_text(encoding='utf-8')) if args.site_copy else None

    bump_versions(old, new)
    bump_text(old, new, old_name, new_name, day)
    if copy:
        site_copy(copy)
    created = scaffold_notes(old, new, new_name, day)
    restamp_translations()
    subprocess.run(['cargo', 'update', '-w', '--offline'], cwd=ROOT, check=True)

    print(f'{old} "{old_name}" -> {new} "{new_name}", dated {day.isoformat()}')
    if created:
        print('created, fill in the TODOs: ' + ', '.join(created))
    if not copy:
        print('website "what\'s new" text was left as it was (no --site-copy)')
    print('now run:\n'
          '  node scripts/sync-readme-locales.mjs --check\n'
          '  node scripts/sync-readme-locales.mjs --validate\n'
          '  bash scripts/check-release-version.sh\n'
          '  bash scripts/check-doc-references.sh\n'
          '  node scripts/check-site.mjs\n'
          '  cargo publish -p memorywhale-cli --dry-run --locked')


if __name__ == '__main__':
    main()
