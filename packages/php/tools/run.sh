#!/usr/bin/env bash
# Checks one PHP package with the one set of tools all of them share.
#
#   run.sh <component> <step>
#
# The component `all` is every package here, the tools themselves among them.
#
# The steps are format, fix, analyse, test, suite, mutants, vectors and
# guard, and check, which is all of them but fix, suite and vectors. `test`
# asks for every line to be run, and `suite` runs the same tests without
# asking it.
#
# A package that hands its work to ext-lunarlight, which is one with an
# `Internal\Extension`, runs its suite twice, without the extension and with
# it, because each run reaches lines the other cannot. `test` holds the lines
# the two ran together to the bar, and `mutants` reads that coverage and
# kills a mutant that either run notices. `guard` runs its vectors four
# times, or in the one mode GUARD_MODE names (pure, native, mismatch, or
# lacking, which takes the variants without a part too), so that CI runs
# each as a job of its own, and holds each run to the engine it is for:
# without the extension no vector reaches it, with it every vector does and
# none reaches the package's own engine, and with an extension that says it
# is of another version, or one built with every component but this one, the
# package answers alone again. With one built without a part of the component, as webhook-sign,
# the whole suite passes, that part answered by the package alone. Where the
# extension cannot be built or loaded, such a package fails here and says
# why: its own code is then all that ran, and a pass would hide that.
#
# `mutants` takes every mutant of the package, but on CI: there a pull
# request's run takes the mutants of the lines its diff adds or changes
# against its base, and a push's those of the lines it brought, from the
# commit the branch was at before it (EVENT, BASE), as .github/scripts/
# mutants.sh does for the crates. A push whose earlier commit is not in the
# history, as after a forced one, takes every mutant. A package whose source
# the diff does not touch has no mutant to take, and passes, saying so.
#
# It needs PHP 8.4, Composer, and pcov or Xdebug, and for a package that
# hands its work over, what bindings/php/library.sh needs to build the
# extension. Composer fetches the tools the lock file names the first time,
# and after that nothing asks the network.
set -euo pipefail

tools="$(cd "$(dirname "$0")" && pwd)"
packages="$(dirname "$tools")"
component="${1:?name the package}"
# Every package is checked even when one before it fails, so that one run
# names every package that does, and the run fails at the end if any did.
if [[ "$component" == all ]]; then
  failed=()
  for manifest in "$packages"/*/composer.json; do
    name="$(basename "$(dirname "$manifest")")"
    "$0" "$name" "${2:?name the step}" || failed+=("$name")
  done
  if (( ${#failed[@]} > 0 )); then
    echo "run.sh: these packages failed: ${failed[*]}" >&2
    exit 1
  fi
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
# written for the package that is checked: at the path given, with what else
# is given added to it.
mkdir -p "$build"
configured() {
  local file="$1" more="${2:-}"
  cat > "$file" <<XML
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
  <source><include><directory>${package}/src</directory></include></source>${more}
</phpunit>
XML
}
configured "${build}/phpunit.xml"
handing=false
# A package that hands its work over asks the extension for its component.
grep -rqF "Extension::answers('${component}')" "${package}/src" && handing=true
library=""

# The library of ext-lunarlight, built where it is not and loaded once to see
# that PHP can, for a package that hands its work to it.
extension() {
  if ! library="$("${packages}/../../bindings/php/library.sh")"; then
    echo "php ${component}: ext-lunarlight cannot be built here (see above), so the suite cannot run with it, and the lines only that run reaches are not run: the package is not checked" >&2
    exit 1
  fi
  if ! php -d "extension=${library}" -r 'exit(extension_loaded("lunarlight") ? 0 : 1);'; then
    echo "php ${component}: this PHP cannot load ${library}, so the suite cannot run with it, and the lines only that run reaches are not run: the package is not checked" >&2
    exit 1
  fi
}

# PHPUnit as Infection runs it on a mutant: without the extension and, for a
# package that hands its work to it, with it, so that a mutant either run
# notices is killed. Its version is asked once. The tests of the group `slow`
# are left out: they take minutes, a mutant is run against every test that
# reaches its line, and what they hold a quick test holds too.
cat > "${build}/runner" <<SH
#!/usr/bin/env bash
set -uo pipefail
if [[ "\$*" == --version ]]; then
  exec php "${tools}/vendor/bin/phpunit" "\$@"
fi
if [[ "${handing}" == false ]]; then
  exec php "${tools}/vendor/bin/phpunit" "\$@" --exclude-group=slow
fi
php "${tools}/vendor/bin/phpunit" "\$@" --exclude-group=slow || exit
exec php -d "extension=\$(cat "${build}/library")" "${tools}/vendor/bin/phpunit" "\$@" --exclude-group=slow
SH
chmod +x "${build}/runner"

cat > "${build}/infection.json5" <<JSON
{
  source: { directories: ["${package}/src"] },
  phpUnit: { configDir: "${build}", customPath: "${build}/runner" },
  bootstrap: "${tools}/bootstrap.php",
  tmpDir: "${build}/infection",
  logs: { text: "${build}/mutants.txt", json: "${build}/mutants.json" },
  timeout: 120,
  minMsi: 100,
  mutators: $(cat "${tools}/mutators.json5"),
}
JSON

shopt -s nullglob
sources=("${package}/src" "${package}/tests" "$package"/*.php)
# What PHPUnit calls during a guard run is the tools' code too, formatted and
# analysed with it.
analysed=("${package}/src" "${package}/tests")
if [[ -d "${package}/guard" ]]; then
  sources+=("${package}/guard")
  analysed+=("${package}/guard")
fi
coverage=(-d "pcov.directory=${packages}" -d 'pcov.exclude=~/vendor/~')

# The suite with its coverage, without the extension and, for a package that
# hands its work to it, with it: merged, as clover.xml for the bar and as the
# coverage and the log Infection starts from.
covered() {
  local runs=("${build}/pure.cov")
  rm -rf "${build}/coverage" "${build}/pure.cov" "${build}/native.cov"
  mkdir -p "${build}/coverage"
  php "${coverage[@]}" "${tools}/vendor/bin/phpunit" --configuration="${build}/phpunit.xml" \
    --no-progress --coverage-php="${build}/pure.cov" --log-junit="${build}/coverage/junit.xml"
  if [[ "$handing" == true ]]; then
    extension
    echo "$library" > "${build}/library"
    echo "php ${component}: again, with ext-lunarlight"
    php -d "extension=${library}" "${coverage[@]}" "${tools}/vendor/bin/phpunit" \
      --configuration="${build}/phpunit.xml" --no-progress --coverage-php="${build}/native.cov"
    runs+=("${build}/native.cov")
  fi
  php "${tools}/merge.php" "$build" "${runs[@]}"
}

# The package's vectors in one run of the guard: watched by guard/Watch.php,
# which writes what each reached, and judged by guard.php. What follows the
# name of the run is given to PHP.
watched() {
  local mode="$1"; shift
  local record="${build}/guard-${mode}.jsonl"
  configured "${build}/guard-${mode}.xml" "
  <extensions>
    <bootstrap class=\"Lunarlight\\Tools\\Guard\\Watch\">
      <parameter name=\"component\" value=\"${component}\"/>
      <parameter name=\"record\" value=\"${record}\"/>
    </bootstrap>
  </extensions>"
  echo "php ${component}: guard: ${mode}"
  php "$@" "${tools}/vendor/bin/phpunit" --configuration="${build}/guard-${mode}.xml" --no-progress "${package}/tests/VectorsTest.php"
  php "${tools}/guard.php" "$component" "$mode" "$record" "${package}/tests/VectorsTest.php"
}

step() {
  local name="$1"
  echo "php ${component}: ${name}"
  case "$name" in
    # php-cs-fixer leaves the length of a line alone, and SonarCloud fails a
    # line over 120 characters (php:S103), so width.php holds every PHP file
    # of the package to that, its data/ among them, before a push reaches it.
    format)
      "${tools}/vendor/bin/php-cs-fixer" check --config="${tools}/format.php" --diff "${sources[@]}"
      php "${tools}/width.php" "$package"
      ;;
    fix) "${tools}/vendor/bin/php-cs-fixer" fix --config="${tools}/format.php" "${sources[@]}" ;;
    analyse) "${tools}/vendor/bin/phpstan" analyse --configuration="${tools}/phpstan.neon" --memory-limit=1G --no-progress "${analysed[@]}" ;;
    test)
      covered
      php "${tools}/coverage.php" "${build}/clover.xml"
      ;;
    # Every mutant that lived, escaped or not reached, is printed from the
    # log after the run, whether the run passed or not, and the log is kept
    # in the build directory, as text and as JSON. A run with no mutant to
    # take passes, as where a diff touches the source but adds or changes no
    # line that can be mutated, such as one that gives a parameter an
    # attribute: Infection would call that a score of 0 against the 100 asked.
    mutants)
      local from="" scope=()
      case "${EVENT:-}" in
        pull_request)
          from="$(git -C "$package" merge-base "${BASE:?BASE is the commit the pull request is made against}" HEAD)"
          ;;
        push)
          if git -C "$package" cat-file -e "${BASE:?BASE is the commit the branch was at before the push}^{commit}" 2>/dev/null; then
            from="$BASE"
          else
            echo "php ${component}: ${BASE} is not a commit of this history, so every mutant is taken"
          fi
          ;;
        # Any other run, a weekly or a local one, takes every mutant.
        *) ;;
      esac
      rm -f "${build}/mutants.txt" "${build}/mutants.json"
      if [[ -n "$from" ]]; then
        if git -C "$package" diff --quiet "$from" HEAD -- "${package}/src"; then
          echo "php ${component}: its source is as it was at ${from}, so there is no mutant to take"
          return
        fi
        scope=(--git-diff-lines --git-diff-base="$from")
      fi
      covered
      local status=0
      "${tools}/vendor/bin/infection" --configuration="${build}/infection.json5" --threads=2 \
        --no-progress --no-interaction --show-mutations=0 --ignore-msi-with-no-mutations ${scope[@]+"${scope[@]}"} \
        --coverage="${build}/coverage" --skip-initial-tests || status=$?
      if [[ -f "${build}/mutants.txt" ]]; then
        echo "php ${component}: the mutants that lived"
        cat "${build}/mutants.txt"
      fi
      return "$status"
      ;;
    # The suite, without the extension and, for a package that hands its
    # work to it, with it, as `test` runs it but with no coverage taken and
    # no bar: what CI's gate holds a package to until P4.0 makes PHP the
    # extension alone, its tests, its vectors and the tools' rule tests among
    # them. `test` and `mutants` hold the rest by hand and in whole.yml.
    suite)
      php "${tools}/vendor/bin/phpunit" --configuration="${build}/phpunit.xml" --no-progress
      if [[ "$handing" == true ]]; then
        extension
        echo "php ${component}: again, with ext-lunarlight"
        php -d "extension=${library}" "${tools}/vendor/bin/phpunit" --configuration="${build}/phpunit.xml" --no-progress
      fi
      ;;
    vectors) "${tools}/vendor/bin/phpunit" --configuration="${build}/phpunit.xml" --no-progress "${package}/tests/VectorsTest.php" ;;
    guard)
      if [[ "$handing" == false ]]; then
        echo "php ${component}: it hands nothing to ext-lunarlight, so there is no hand-off to hold"
        return
      fi
      case "${GUARD_MODE:-}" in
        "" | pure | native | mismatch | lacking) ;;
        *) echo "run.sh: there is no guard mode ${GUARD_MODE}" >&2; exit 2 ;;
      esac
      extension
      [[ -n "${GUARD_MODE:-}" && "$GUARD_MODE" != pure ]] || watched pure
      [[ -n "${GUARD_MODE:-}" && "$GUARD_MODE" != native ]] || watched native -d "extension=${library}"
      [[ -n "${GUARD_MODE:-}" && "$GUARD_MODE" != mismatch ]] ||
        watched mismatch -d "extension=${library}" -d lunarlight.guard_version=another
      [[ -z "${GUARD_MODE:-}" || "$GUARD_MODE" == lacking ]] || return 0
      # A variant of the extension without the component: the package sees
      # that it is not there, rather than calling a class that is missing.
      local lacking
      if ! lacking="$("${packages}/../../bindings/php/library.sh" --without "$component")"; then
        echo "php ${component}: ext-lunarlight without ${component} cannot be built here (see above), so the hand-off to a variant without it is not held" >&2
        exit 1
      fi
      watched lacking -d "extension=${lacking}"
      # A variant without each part of the component that a build may leave
      # out, as webhook-sign: the whole suite passes with it, the part done
      # by the package's own code.
      local part without
      while read -r part; do
        if ! without="$("${packages}/../../bindings/php/library.sh" --without "$part")"; then
          echo "php ${component}: ext-lunarlight without ${part} cannot be built here (see above), so the hand-off to a variant without it is not held" >&2
          exit 1
        fi
        echo "php ${component}: guard: without ${part}"
        php -d "extension=${without}" "${tools}/vendor/bin/phpunit" --configuration="${build}/phpunit.xml" --no-progress
      done < <(sed -n "s/^\(${component}-[a-z]*\) = .*/\1/p" "${packages}/../../bindings/php/Cargo.toml")
      ;;
    # Each step runs as a process of its own, so that one failing does not
    # keep the others, the mutants among them, from running.
    check)
      local each failed=()
      for each in format analyse test mutants guard; do
        "$0" "$component" "$each" || failed+=("$each")
      done
      if (( ${#failed[@]} > 0 )); then
        echo "php ${component}: these steps failed: ${failed[*]}" >&2
        exit 1
      fi
      ;;
    *) echo "run.sh: there is no step ${name}" >&2; exit 2 ;;
  esac
}

step "${2:?name the step}"
