#!/usr/bin/env bash
# Builds ext-lunarlight against the PHP on the PATH, through library.sh, or
# takes the one LUNARLIGHT_PHP_EXTENSION names, as tests/suite.rs names the
# library cargo built for it, and checks what it registers: that PHP loads it under its name, and that each
# component it carries, and each part of one such as webhook-sign, has its
# version, the main workspace's, which every component's manifest takes.
# Then it runs the tests under `tests/` with the extension loaded: the
# vectors of every component it carries, answered by its native classes, and
# that nothing the extension holds can be printed. The tests are told the
# library as LUNARLIGHT_PHP_LIBRARY, for a PHP of their own to load. The
# tests of the group `slow`, which take minutes where the others take a
# moment, are left out, and with `--slow` they are run alone, so that a run
# for each mutant can leave them out: what they hold a quick test holds too.
#
# It needs what library.sh needs: PHP 8.4 or later with php-config, and
# libclang.
#
# usage: vectors.sh [--slow]
set -euo pipefail

case "${1:-}" in
  "") picked=(--exclude-group=slow) ;;
  --slow) picked=(--group=slow) ;;
  *) echo "usage: vectors.sh [--slow]" >&2; exit 2 ;;
esac

cd "$(dirname "$0")/../.."

library="$(bindings/php/library.sh)"

version="$(awk -F'"' '/^\[workspace.package\]/ { found = 1 } found && /^version/ { print $2; exit }' Cargo.toml)"
failed=0
# The parts of a component that a build may leave out, each registered with a
# version of its own beside the component's.
parts() {
  case "$1" in
    webhook) echo webhook-sign ;;
    *) ;;
  esac
}
for component in backoff cbor clock codegen crawl crypto crypto-rustcrypto csv glob ip json jsonld locale messageformat named problem redact schedule secret shown sse statement trace units webhook yaml; do
  if ! grep -q '^version.workspace = true' "crates/lunarlight-${component}/Cargo.toml"; then
    echo "php: crates/lunarlight-${component} has a version of its own, and the extension registers the workspace's" >&2
    failed=1
  fi
  for registered_as in "$component" $(parts "$component"); do
    constant="LUNARLIGHT_$(echo "$registered_as" | tr '[:lower:]' '[:upper:]' | tr - _)_VERSION"
    registered="$(php -n -d "extension=${library}" -r "echo extension_loaded('lunarlight') && defined('${constant}') ? constant('${constant}') : 'nothing';")"
    if [[ "$registered" != "$version" ]]; then
      echo "php: ${constant} is ${registered}, and the workspace is at ${version}" >&2
      failed=1
    fi
  done
done
[[ "$failed" == 0 ]] || exit "$failed"

tests="${PWD}/bindings/php/tests"
tools="$(bindings/php/tests/tools.sh)"
build="${tests}/build"
mkdir -p "$build"
cat > "${build}/phpunit.xml" <<XML
<?xml version="1.0" encoding="UTF-8"?>
<phpunit bootstrap="${tests}/bootstrap.php" cacheDirectory="${build}/phpunit"
         beStrictAboutOutputDuringTests="true" failOnEmptyTestSuite="true" failOnRisky="true"
         failOnWarning="true" failOnDeprecation="true" failOnNotice="true" failOnSkipped="true">
  <php>
    <ini name="error_reporting" value="-1"/>
    <ini name="memory_limit" value="512M"/>
    <ini name="zend.assertions" value="1"/>
    <env name="LUNARLIGHT_PHP_LIBRARY" value="${library}"/>
  </php>
  <testsuites>
    <testsuite name="ext-lunarlight">
      <directory>${tests}</directory>
      <exclude>${tests}/vendor</exclude>
      <exclude>${build}</exclude>
    </testsuite>
  </testsuites>
</phpunit>
XML
php -d "extension=${library}" "${tools}/phpunit" -c "${build}/phpunit.xml" "${picked[@]}"
