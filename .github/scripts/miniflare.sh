#!/usr/bin/env bash
# Prints the directory Miniflare is in, which is the one LUNARLIGHT_MINIFLARE
# names. Without it, Miniflare is installed into target/workerd from the
# lockfile in .github/workerd. It needs node.
set -euo pipefail

cd "$(dirname "$0")/../.."

if [[ -z "${LUNARLIGHT_MINIFLARE:-}" ]]; then
  # `npm ci` installs what the lockfile names and nothing else, and runs no
  # package's install script. It installs under target/, which every check
  # that walks the tree leaves out.
  LUNARLIGHT_MINIFLARE="${PWD}/target/workerd"
  mkdir -p "$LUNARLIGHT_MINIFLARE"
  cp .github/workerd/package.json .github/workerd/package-lock.json "$LUNARLIGHT_MINIFLARE/"
  npm ci --ignore-scripts --no-audit --no-fund --prefix "$LUNARLIGHT_MINIFLARE" >&2
fi
echo "$LUNARLIGHT_MINIFLARE"
