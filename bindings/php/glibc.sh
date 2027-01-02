#!/usr/bin/env bash
# Holds a built lunarlight.so to the oldest glibc a release's archives for
# Linux load on, OLDEST_GLIBC (toolchain.sh): each symbol it takes of glibc
# names the version that brought it, and a system with an older one refuses
# the library whole.
#
# usage: glibc.sh <library>
set -euo pipefail

# shellcheck source=toolchain.sh
. "$(dirname "$0")/toolchain.sh"
library="${1:?usage: glibc.sh <library>}"
symbols="$(objdump -T "$library")"
# What a glibc keeps for itself is of no version another has.
if grep -q 'GLIBC_PRIVATE' <<<"$symbols"; then
  echo "php: ${library} takes a symbol glibc keeps for itself" >&2
  exit 1
fi
newest="$(grep -o 'GLIBC_[0-9][0-9.]*' <<<"$symbols" | sed 's/^GLIBC_//' | sort -Vu | tail -n 1 || true)"
if [[ -z "$newest" ]]; then
  echo "php: ${library} names no version of glibc, so it is no library built for one" >&2
  exit 1
fi
if [[ "$(printf '%s\n%s\n' "$newest" "$OLDEST_GLIBC" | sort -V | tail -n 1)" != "$OLDEST_GLIBC" ]]; then
  echo "php: ${library} needs glibc ${newest}, and a release's archives load on ${OLDEST_GLIBC}:" >&2
  grep -F "GLIBC_${newest}" <<<"$symbols" >&2
  exit 1
fi
echo "php: ${library} needs glibc ${newest}, and loads on ${OLDEST_GLIBC}" >&2
