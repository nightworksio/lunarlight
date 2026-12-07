#!/usr/bin/env bash
# Builds ext-lunarlight for release with the features named, against the PHP
# on the PATH, and copies the library to
# ${CARGO_TARGET_DIR:-bindings/php/target}/ext-lunarlight/<features joined by ->/
# under the name PHP loads it by, lunarlight.so. It prints that directory,
# and nothing else: what cargo writes goes to stderr.
#
# A feature is a component (`redact`), a layer (`engines`), or `default`,
# which is every component the extension carries and what a release
# attaches (ADR-0011). It is never built with `guard`, which is for tests.
#
# It needs what library.sh needs: PHP 8.4 or later with php-config, and
# libclang.
#
# usage: build.sh <feature>[,<feature>…]
set -euo pipefail

features="${1:?usage: build.sh <feature>[,<feature>…], such as default, engines or redact,webhook}"
if [[ ",${features}," == *,guard,* ]]; then
  echo "php: guard is for the tests alone, and no release carries it" >&2
  exit 2
fi

here="$(cd "$(dirname "$0")" && pwd)"
if ! command -v php-config > /dev/null; then
  echo "php: php-config is not on the PATH; install PHP 8.4 or later with its development files" >&2
  exit 1
fi
if [[ "$(uname)" == Darwin && -z "${DYLD_FALLBACK_LIBRARY_PATH:-}" ]]; then
  DYLD_FALLBACK_LIBRARY_PATH="$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/lib"
  export DYLD_FALLBACK_LIBRARY_PATH
fi

cargo build --locked --release --manifest-path "${here}/Cargo.toml" \
  --no-default-features --features "$features" >&2
target="${CARGO_TARGET_DIR:-${here}/target}"
[[ "$target" == /* ]] || target="${PWD}/${target}"
library="${target}/release/liblunarlight.so"
[[ -f "$library" ]] || library="${target}/release/liblunarlight.dylib"
if [[ ! -f "$library" ]]; then
  echo "php: cargo built no liblunarlight under ${target}/release" >&2
  exit 1
fi
out="${target}/ext-lunarlight/${features//,/-}"
mkdir -p "$out"
cp "$library" "${out}/lunarlight.so"
echo "$out"
