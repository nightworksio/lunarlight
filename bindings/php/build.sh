#!/usr/bin/env bash
# Builds ext-lunarlight for release with the features named, against the PHP
# on the PATH, and copies the library to
# ${CARGO_TARGET_DIR:-bindings/php/target}/ext-lunarlight/<features joined by ->/
# under the name PHP loads it by, lunarlight.so. It prints that directory,
# and nothing else: what cargo writes goes to stderr.
#
# A feature is a component (`redact`), a layer (`engines`), or `default`,
# which is every component the extension carries and what a release
# attaches (ADR-0011).
#
# It needs what library.sh needs: PHP 8.4 or later with php-config, and
# libclang.
#
# With LUNARLIGHT_OLDEST_GLIBC=1, which release.sh sets on Linux, the library
# is linked by zig against OLDEST_GLIBC (toolchain.sh) and held to it
# (glibc.sh), so it loads on a system older than the one it is built on. That
# needs the cargo-zigbuild .github/scripts/install-tool.sh installs and the
# ziglang of .github/wheel-tools.txt. Without it, the machine's own glibc is
# the oldest it loads on.
#
# usage: build.sh <feature>[,<feature>…]
set -euo pipefail

features="${1:?usage: build.sh <feature>[,<feature>…], such as default, engines or redact,webhook}"

here="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=toolchain.sh
. "$(dirname "$0")/toolchain.sh"
needs_php_config
finds_libclang

target="${CARGO_TARGET_DIR:-${here}/target}"
[[ "$target" == /* ]] || target="${PWD}/${target}"
if [[ "${LUNARLIGHT_OLDEST_GLIBC:-}" == 1 ]]; then
  host="$(rustc --print host-tuple)"
  build=(zigbuild --target "${host}.${OLDEST_GLIBC}")
  built="${target}/${host}/release"
else
  build=(build)
  built="${target}/release"
fi
cargo "${build[@]}" --locked --release --manifest-path "${here}/Cargo.toml" \
  --no-default-features --features "$features" >&2
library="${built}/liblunarlight.so"
[[ -f "$library" ]] || library="${built}/liblunarlight.dylib"
if [[ ! -f "$library" ]]; then
  echo "php: cargo built no liblunarlight under ${built}" >&2
  exit 1
fi
if [[ "${LUNARLIGHT_OLDEST_GLIBC:-}" == 1 ]]; then
  "${here}/glibc.sh" "$library"
fi
out="${target}/ext-lunarlight/${features//,/-}"
mkdir -p "$out"
cp "$library" "${out}/lunarlight.so"
echo "$out"
