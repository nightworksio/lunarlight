#!/usr/bin/env bash
# Builds ext-lunarlight once, as library.sh does, and copies the library
# into a directory. A job that sets LUNARLIGHT_PHP_EXTENSION to it then
# builds nothing.
#
# usage: php-build.sh <directory>
set -euo pipefail

cd "$(dirname "$0")/../.."
out="${1:?usage: php-build.sh <directory>}"
mkdir -p "$out"

library="$(bindings/php/library.sh)"
cp "$library" "${out}/"
ls -R "$out"
