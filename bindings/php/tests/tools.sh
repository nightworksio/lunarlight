#!/usr/bin/env bash
# Installs the tools the extension's PHP is tested, analysed and formatted
# with, from this directory's composer.json and composer.lock, where they are
# missing or older than the lockfile, and prints the directory of their
# commands. They are the extension's own: no tool or class of a Composer
# package of this repository is among them, so its tests load nothing but
# the extension and what they test it with.
#
# Given a directory, it installs that one's instead: packages/php/lunarlight,
# whose adapters are tested with the frameworks they adapt to, which the
# extension's own tests have no use for.
#
# usage: tools.sh [<directory>]
set -euo pipefail

here="$(cd "${1:-$(dirname "$0")}" && pwd)"
installed="${here}/vendor/composer/installed.json"
if [[ ! -f "$installed" || "${here}/composer.lock" -nt "$installed" ]]; then
  composer --working-dir="$here" install --no-interaction --no-progress --quiet >&2
  touch "$installed"
fi
echo "${here}/vendor/bin"
