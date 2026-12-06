#!/usr/bin/env bash
# Builds ext-lunarlight against the PHP on the PATH and checks what it
# registers: that PHP loads it under its name, and that each component it
# carries has its version, the workspace's, which every component's manifest
# takes.
#
# It needs PHP 8.4 or later with php-config, and libclang for the bindings
# ext-php-rs generates. On macOS the build script finds Xcode's libclang
# through DYLD_FALLBACK_LIBRARY_PATH, which this sets where it is not.
#
# usage: vectors.sh
set -euo pipefail

cd "$(dirname "$0")/../.."

if ! command -v php-config > /dev/null; then
  echo "php: php-config is not on the PATH; install PHP 8.4 or later with its development files" >&2
  exit 1
fi
if [[ "$(uname)" == Darwin && -z "${DYLD_FALLBACK_LIBRARY_PATH:-}" ]]; then
  DYLD_FALLBACK_LIBRARY_PATH="$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/lib"
  export DYLD_FALLBACK_LIBRARY_PATH
fi

cargo build --locked -p lunarlight-php
target="${CARGO_TARGET_DIR:-target}"
[[ "$target" == /* ]] || target="${PWD}/${target}"
library="${target}/debug/liblunarlight.so"
[[ -f "$library" ]] || library="${target}/debug/liblunarlight.dylib"

version="$(awk -F'"' '/^\[workspace.package\]/ { found = 1 } found && /^version/ { print $2; exit }' Cargo.toml)"
failed=0
for component in locale messageformat redact statement webhook; do
  if ! grep -q '^version.workspace = true' "crates/lunarlight-${component}/Cargo.toml"; then
    echo "php: crates/lunarlight-${component} has a version of its own, and the extension registers the workspace's" >&2
    failed=1
  fi
  constant="LUNARLIGHT_$(echo "$component" | tr a-z A-Z)_VERSION"
  registered="$(php -n -d "extension=${library}" -r "echo extension_loaded('lunarlight') && defined('${constant}') ? constant('${constant}') : 'nothing';")"
  if [[ "$registered" != "$version" ]]; then
    echo "php: ${constant} is ${registered}, and the workspace is at ${version}" >&2
    failed=1
  fi
done
exit "$failed"
