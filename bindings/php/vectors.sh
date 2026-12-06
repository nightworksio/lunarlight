#!/usr/bin/env bash
# Builds ext-lunarlight against the PHP on the PATH and checks what it
# registers: that PHP loads it under its name, and that each component it
# carries has its version, the workspace's, which every component's manifest
# takes. Then it runs the tests under `tests/` with the extension loaded: the
# vectors of the components without a Composer package, answered by their
# native classes, and that nothing the extension holds can be printed.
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
[[ "$failed" == 0 ]] || exit "$failed"

tools="packages/php/tools"
installed="${tools}/vendor/composer/installed.json"
if [[ ! -f "$installed" || "${tools}/composer.lock" -nt "$installed" ]]; then
  composer --working-dir="$tools" install --no-interaction --no-progress --quiet
  touch "$installed"
fi
build="${target}/php"
mkdir -p "$build"
cat > "${build}/phpunit.xml" <<XML
<?xml version="1.0" encoding="UTF-8"?>
<phpunit bootstrap="${PWD}/bindings/php/tests/bootstrap.php" cacheDirectory="${build}/phpunit"
         beStrictAboutOutputDuringTests="true" failOnEmptyTestSuite="true" failOnRisky="true"
         failOnWarning="true" failOnDeprecation="true" failOnNotice="true" failOnSkipped="true">
  <php>
    <ini name="error_reporting" value="-1"/>
    <ini name="memory_limit" value="512M"/>
    <ini name="zend.assertions" value="1"/>
  </php>
  <testsuites>
    <testsuite name="ext-lunarlight"><directory>${PWD}/bindings/php/tests</directory></testsuite>
  </testsuites>
</phpunit>
XML
php -d "extension=${library}" "${tools}/vendor/bin/phpunit" -c "${build}/phpunit.xml"
