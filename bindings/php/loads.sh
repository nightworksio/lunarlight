#!/usr/bin/env bash
# Builds ext-lunarlight against the PHP on the PATH (library.sh) and has
# every PHP started after this load it: an ini of its own in a directory of
# its own, which PHP_INI_SCAN_DIR adds to those PHP reads. A tool that starts
# PHP again for each run, as Infection does for each mutant, needs it in
# every one, which no `-d` handed to the first reaches. Where GITHUB_ENV
# names a file, as in a job of CI, the variable is written there for every
# later step; else the line that exports it is printed, for a shell to eval.
#
# The ini turns off the arguments of a trace, as php.ini-production does and
# vectors.sh does for each run: a test that reads them turns them on itself.
#
# It needs what library.sh needs: PHP 8.4 or later with php-config, and
# libclang.
#
# usage: loads.sh <directory>
set -euo pipefail

directory="${1:?usage: loads.sh <directory>}"
library="$("$(dirname "$0")/library.sh")"
mkdir -p "$directory"
directory="$(cd "$directory" && pwd)"
printf 'extension=%s\nzend.exception_ignore_args=1\n' "$library" > "${directory}/lunarlight.ini"
# The leading separator keeps the directory PHP was built to read before it.
scan=":${directory}"
if [[ -n "${GITHUB_ENV:-}" ]]; then
  echo "PHP_INI_SCAN_DIR=${scan}" >> "$GITHUB_ENV"
else
  printf 'export PHP_INI_SCAN_DIR=%q\n' "$scan"
fi
if ! PHP_INI_SCAN_DIR="$scan" php -r 'exit(extension_loaded("lunarlight") ? 0 : 1);'; then
  echo "php: PHP does not load ${library} through ${directory}/lunarlight.ini" >&2
  exit 1
fi
