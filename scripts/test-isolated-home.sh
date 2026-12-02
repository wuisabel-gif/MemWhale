#!/usr/bin/env bash
# Run the Rust tests with an empty fake HOME and no data-dir override, then
# fail if any test wrote under it. A test that resolves the default data
# directory would otherwise create or migrate the developer's real store.
#
# Usage: scripts/test-isolated-home.sh [cargo test arguments]
set -euo pipefail

if [ "$#" -eq 0 ]; then
  set -- -p memorywhale-core -p memorywhale-cli
fi

real_home="$HOME"
fake_home="$(mktemp -d)"
trap 'rm -rf "$fake_home"' EXIT

env -u MEMORYWHALE_DATA_DIR -u XDG_DATA_HOME -u XDG_CONFIG_HOME -u XDG_CACHE_HOME \
  HOME="$fake_home" \
  CARGO_HOME="${CARGO_HOME:-$real_home/.cargo}" \
  RUSTUP_HOME="${RUSTUP_HOME:-$real_home/.rustup}" \
  cargo test "$@"

leaked="$(find "$fake_home" -mindepth 1)"
if [ -n "$leaked" ]; then
  echo "error: tests wrote under HOME instead of a temporary directory:" >&2
  echo "$leaked" | sed "s|^$fake_home|  ~|" >&2
  echo "Set MEMORYWHALE_DATA_DIR (or HOME for spawned processes) to a temp dir in the test." >&2
  exit 1
fi
echo "ok: tests left HOME untouched"
