#!/usr/bin/env bash
# Checks one PHP package with the one set of tools all of them share.
#
#   run.sh <component> <step>
#
# The component `all` is every package here, the tools themselves among them.
#
# The steps are format, fix, analyse, test, mutants and vectors, and check,
# which is all of them but fix. `test` asks for every line to be run.
#
# It needs PHP 8.4, Composer, and pcov or Xdebug. Composer fetches the tools
# the lock file names the first time, and after that nothing asks the network.
set -euo pipefail

tools="$(cd "$(dirname "$0")" && pwd)"
packages="$(dirname "$tools")"
component="${1:?name the package}"
if [[ "$component" == all ]]; then
  for manifest in "$packages"/*/composer.json; do
    "$0" "$(basename "$(dirname "$manifest")")" "${2:?name the step}"
  done
  exit
fi

package="${packages}/${component}"
build="${tools}/build/${component}"

if [[ ! -f "${package}/composer.json" ]]; then
  echo "run.sh: there is no package ${component}" >&2
  exit 2
fi

installed="${tools}/vendor/composer/installed.json"
if [[ ! -f "$installed" || "${tools}/composer.lock" -nt "$installed" ]]; then
  composer --working-dir="$tools" install --no-interaction --no-progress --quiet
  touch "$installed"
fi

# PHPUnit and Infection take their directories from a file only, so the file is
# written for the package that is checked.
mkdir -p "$build"
cat > "${build}/phpunit.xml" <<XML
<?xml version="1.0" encoding="UTF-8"?>
<phpunit bootstrap="${tools}/bootstrap.php" cacheDirectory="${build}/phpunit"
         beStrictAboutOutputDuringTests="true" failOnEmptyTestSuite="true" failOnRisky="true"
         failOnWarning="true" failOnDeprecation="true" failOnNotice="true" failOnSkipped="true"
         displayDetailsOnTestsThatTriggerWarnings="true" displayDetailsOnTestsThatTriggerDeprecations="true"
         displayDetailsOnTestsThatTriggerNotices="true">
  <php>
    <ini name="error_reporting" value="-1"/>
    <ini name="memory_limit" value="512M"/>
    <ini name="zend.assertions" value="1"/>
  </php>
  <testsuites>
    <testsuite name="${component}"><directory>${package}/tests</directory></testsuite>
  </testsuites>
  <source><include><directory>${package}/src</directory></include></source>
</phpunit>
XML
cat > "${build}/infection.json5" <<JSON
{
  source: { directories: ["${package}/src"] },
  phpUnit: { configDir: "${build}", customPath: "${tools}/vendor/bin/phpunit" },
  bootstrap: "${tools}/bootstrap.php",
  tmpDir: "${build}/infection",
  logs: { text: "${build}/mutants.txt" },
  timeout: 120,
  minMsi: 100,
  mutators: $(cat "${tools}/mutators.json5"),
}
JSON

shopt -s nullglob
sources=("${package}/src" "${package}/tests" "$package"/*.php)
coverage=(-d "pcov.directory=${packages}" -d 'pcov.exclude=~/vendor/~')

step() {
  local name="$1"
  echo "php ${component}: ${name}"
  case "$name" in
    format) "${tools}/vendor/bin/php-cs-fixer" check --config="${tools}/format.php" --diff "${sources[@]}" ;;
    fix) "${tools}/vendor/bin/php-cs-fixer" fix --config="${tools}/format.php" "${sources[@]}" ;;
    analyse) "${tools}/vendor/bin/phpstan" analyse --configuration="${tools}/phpstan.neon" --memory-limit=1G --no-progress "${package}/src" "${package}/tests" ;;
    test)
      php "${coverage[@]}" "${tools}/vendor/bin/phpunit" --configuration="${build}/phpunit.xml" \
        --no-progress --coverage-clover="${build}/clover.xml"
      php "${tools}/coverage.php" "${build}/clover.xml"
      ;;
    mutants) "${tools}/vendor/bin/infection" --configuration="${build}/infection.json5" --threads=2 \
        --no-progress --no-interaction --show-mutations=max --initial-tests-php-options="${coverage[*]}" ;;
    vectors) "${tools}/vendor/bin/phpunit" --configuration="${build}/phpunit.xml" --no-progress "${package}/tests/VectorsTest.php" ;;
    check) for each in format analyse test mutants; do step "$each"; done ;;
    *) echo "run.sh: there is no step ${name}" >&2; exit 2 ;;
  esac
}

step "${2:?name the step}"
