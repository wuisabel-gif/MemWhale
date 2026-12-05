# Releasing

How a MemoryWhale release is cut. One script prepares the branch; the release
workflow does the publishing once a tag is pushed.

## 1. Prepare the branch

From a clean branch off `main`:

```bash
python3 scripts/prepare-release.py 0.36.0 "Release Name" --site-copy copy.json
```

The script bumps the product version everywhere it is written, sets the
release name and date in every README language, updates `SECURITY.md`,
`Cargo.lock`, and the checksum stamped in the translated READMEs, and creates
a skeleton `docs/releases/<version>.md` and `CHANGELOG.md` entry. It only
edits files. Run it with `--help` for the format of `copy.json`, the website's
"what's new" text in all ten site languages.

Then, by hand:

- Fill in the `TODO`s in the release notes and the changelog entry.
- If `memorywhale-core` changed, bump its version in
  `crates/memorywhale-core/Cargo.toml` and the dependency in
  `crates/mw-cli/Cargo.toml`. The script leaves core alone.

## 2. Check

```bash
node scripts/sync-readme-locales.mjs --check
node scripts/sync-readme-locales.mjs --validate
bash scripts/check-release-version.sh
bash scripts/check-doc-references.sh
node scripts/check-site.mjs
cargo publish -p memorywhale-cli --dry-run --locked
```

## 3. Merge, tag, publish

1. Open the release pull request and merge it once every check passes.
2. Wait for CI on `main` to pass for the merge commit.
3. Tag that commit and push the tag:

   ```bash
   git tag -a v0.36.0 -m "MemoryWhale 0.36.0 — Release Name" origin/main
   git push origin v0.36.0
   ```

4. The release workflow builds the binaries and desktop apps, publishes to
   crates.io (core first), creates the GitHub release, and opens a pull
   request that updates the Homebrew formula.
5. Compare the formula's `sha256` with the tag's source archive, then merge
   that pull request:

   ```bash
   curl -sL https://github.com/wuisabel-gif/MemWhale/archive/refs/tags/v0.36.0.tar.gz | shasum -a 256
   ```

6. Confirm `brew upgrade memorywhale` installs the new version and the
   website shows it.
