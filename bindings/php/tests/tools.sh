#!/usr/bin/env bash
# Installs the tools the extension's PHP is tested, analysed and formatted
# with, from this directory's composer.json and composer.lock, where they are
# missing or older than the lockfile, and prints the directory of their
# commands. They are the extension's own: no tool or class of a Composer
# package of this repository is among them, so its tests load nothing but
# the extension and what they test it with.
#
# usage: tools.sh
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
installed="${here}/vendor/composer/installed.json"
if [[ ! -f "$installed" || "${here}/composer.lock" -nt "$installed" ]]; then
  composer --working-dir="$here" install --no-interaction --no-progress --quiet >&2
  touch "$installed"
fi
echo "${here}/vendor/bin"
