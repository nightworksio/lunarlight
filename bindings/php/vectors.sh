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
# With `--first`, the quick tests are run up to the first that fails, which
# is the answer for a mutant; without it every test is run, the adapters'
# too where one of the extension's fails, and each that fails is told.
# Beside the quick tests run those of nightworksio/lunarlight's adapters,
# with the frameworks they adapt to, which tests/tools.sh installs from the
# package's composer.lock.
#
# It needs what library.sh needs: PHP 8.4 or later with php-config, and
# libclang; and Composer.
#
# usage: vectors.sh [--first | --slow]
set -euo pipefail

until=()
case "${1:-}" in
  "") picked=(--exclude-group=slow) ;;
  # PHPUnit's defects are an error, a failure, a warning and a risky test;
  # the other three fail the suite by its configuration, so they end it too.
  --first)
    picked=(--exclude-group=slow)
    until=(--stop-on-defect --stop-on-deprecation --stop-on-notice --stop-on-skipped)
    ;;
  --slow) picked=(--group=slow) ;;
  *) echo "usage: vectors.sh [--first | --slow]" >&2; exit 2 ;;
esac

cd "$(dirname "$0")/../.."

library="$(bindings/php/library.sh)"

version="$(awk -F'"' '/^\[workspace.package\]/ { found = 1 } found && /^version/ { print $2; exit }' Cargo.toml)"
failed=0
# What the extension carries: the features its layers and its default name,
# each a component, or a part of one that a build may leave out, which is
# registered with a version of its own beside the component's.
layers='default|base|values|engines|edges|proof'
carries="$(awk -v layers="^(${layers}) = " '
  /^\[/ { within = $0 == "[features]" }
  within && $0 ~ layers { sub(/^[^=]*=/, ""); gsub(/[^a-z0-9-]+/, "\n"); print }
' bindings/php/Cargo.toml | grep . | grep -vxE "$layers" | sort -u)"
carried=()
for component in $carries; do
  manifest="crates/lunarlight-${component}/Cargo.toml"
  if [[ -f "$manifest" ]] && ! grep -q '^version.workspace = true' "$manifest"; then
    echo "php: crates/lunarlight-${component} has a version of its own, and the extension registers the workspace's" >&2
    failed=1
  fi
  carried+=("LUNARLIGHT_$(tr '[:lower:]-' '[:upper:]_' <<<"$component")_VERSION")
done
# One PHP answers for all of them, a line to each: this runs for every mutant.
# shellcheck disable=SC2016 # PHP's variables
answers="$(php -n -d "extension=${library}" -r '
  foreach (array_slice($argv, 1) as $constant) {
      $registered = extension_loaded("lunarlight") && defined($constant) ? constant($constant) : "nothing";
      echo $constant, " ", $registered, "\n";
  }' -- "${carried[@]}")"
while read -r constant registered; do
  if [[ "$registered" != "$version" ]]; then
    echo "php: ${constant:-the extension} is ${registered:-nothing}, and the workspace is at ${version}" >&2
    failed=1
  fi
done <<<"$answers"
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
# Whether an exception keeps the arguments of its trace is told each run, as
# php.ini-production has it and CI's PHP is set up with, and not left to the
# machine's php.ini: printing one that kept them prints the PHPUnit objects
# below it, every case of a component's vectors among them, past the memory
# the tests are given. A test that reads the arguments turns them on itself.
settings=(-d "extension=${library}" -d zend.exception_ignore_args=1)
php "${settings[@]}" "${tools}/phpunit" -c "${build}/phpunit.xml" "${picked[@]}" ${until[@]+"${until[@]}"} || failed="$?"
if [[ "$failed" != 0 && "${1:-}" == --first ]]; then
  exit "$failed"
fi

# The adapters of nightworksio/lunarlight, with the frameworks they adapt to,
# over the same library. They are quick, so they run beside the quick tests.
if [[ "${1:-}" != --slow ]]; then
  package="${PWD}/packages/php/lunarlight"
  adapters="$(bindings/php/tests/tools.sh "$package")"
  php "${settings[@]}" "${adapters}/phpunit" -c "${package}/phpunit.xml.dist" ${until[@]+"${until[@]}"} || failed="$?"
fi
exit "$failed"
