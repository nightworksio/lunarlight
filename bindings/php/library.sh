#!/usr/bin/env bash
# Builds ext-lunarlight against the PHP on the PATH and prints where the
# library is that PHP loads, and nothing else: what cargo writes goes to
# stderr. `vectors.sh` loads it where it is run by itself; the extension's
# own suite, tests/suite.rs, hands `vectors.sh` the default build cargo made
# for it instead. Where LUNARLIGHT_PHP_EXTENSION names a library already
# built, that one is printed and nothing is built.
#
# The extension is a workspace of its own, which builds against PHP 8.4 or
# later with php-config, and against libclang for the bindings ext-php-rs
# generates. On macOS the build script finds Xcode's libclang through
# DYLD_FALLBACK_LIBRARY_PATH, which this sets where it is not.
#
# usage: library.sh
set -euo pipefail

if [[ -n "${LUNARLIGHT_PHP_EXTENSION:-}" ]]; then
  if [[ ! -f "$LUNARLIGHT_PHP_EXTENSION" ]]; then
    echo "php: LUNARLIGHT_PHP_EXTENSION names ${LUNARLIGHT_PHP_EXTENSION}, which does not exist" >&2
    exit 1
  fi
  echo "$LUNARLIGHT_PHP_EXTENSION"
  exit 0
fi

here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=toolchain.sh
. "$(dirname "$0")/toolchain.sh"
needs_php_config
finds_libclang

cargo build --locked --manifest-path "${here}/Cargo.toml" >&2
target="${CARGO_TARGET_DIR:-${here}/target}"
[[ "$target" == /* ]] || target="${PWD}/${target}"
library="${target}/debug/liblunarlight.so"
[[ -f "$library" ]] || library="${target}/debug/liblunarlight.dylib"
if [[ ! -f "$library" ]]; then
  echo "php: cargo built no liblunarlight under ${target}/debug" >&2
  exit 1
fi
echo "$library"
