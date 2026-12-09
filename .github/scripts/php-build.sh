#!/usr/bin/env bash
# Builds ext-lunarlight once, as library.sh does, and each variant VARIANTS
# names, and copies them into a directory laid out as library.sh lays them:
# the library, and each variant in `without-<variant>/` beside it. A job
# that sets LUNARLIGHT_PHP_EXTENSION to that library then builds nothing.
#
# usage: php-build.sh <directory>
set -euo pipefail

cd "$(dirname "$0")/../.."
out="${1:?usage: php-build.sh <directory>}"
mkdir -p "$out"

library="$(bindings/php/library.sh)"
cp "$library" "${out}/"
for variant in ${VARIANTS:-}; do
  built="$(bindings/php/library.sh --without "$variant")"
  mkdir -p "${out}/without-${variant}"
  cp "$built" "${out}/without-${variant}/"
done
ls -R "$out"
