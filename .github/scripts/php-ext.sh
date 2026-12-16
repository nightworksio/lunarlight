#!/usr/bin/env bash
# The gates of ext-lunarlight. It is a workspace of its own under
# bindings/php, because it builds against a PHP with php-config and against
# libclang, which no gate of the main workspace asks a machine to have. So
# no gate of the main workspace reaches it, and each step here runs from
# inside it, by the main workspace's rustfmt.toml, which is found above it,
# and its own clippy.toml and deny.toml. Its advisories are advisories.sh's,
# which reads every lockfile.
#
# usage: php-ext.sh [<step>...]
#   fmt clippy deny analyse vectors features coverage mutants, in the order
#   given. `check`, the default, is every step but features, coverage and
#   mutants.
#
# fmt and analyse read the extension's PHP, its tests and its stubs in
# packages/php/lunarlight, with the tools bindings/php/tests/tools.sh
# installs (Composer): php-cs-fixer by tests/format.php, the width of a
# line, and PHPStan by tests/phpstan.neon, which reads the classes the tests
# use from the stubs. analyse reads the package's adapters and their tests
# too, by its phpstan.neon, with the frameworks they adapt to, which
# tools.sh installs from the package's own composer.lock.
#
# features is clippy once without the extension's features and once with
# each alone, by cargo hack, so a component or a part a build takes alone
# builds clean by itself. It builds the extension once for each, so `check`
# leaves it out and CI runs it as a job of its own.
#
# vectors is the extension's suite as cargo runs it, bindings/php/tests/suite.rs:
# PHP loads the library cargo built for the test, the build a release
# carries, and vectors.sh runs the tests under bindings/php/tests with it. It
# needs what clippy needs, and Composer.
#
# coverage is that suite under cargo llvm-cov, which builds the library
# instrumented; the PHP the test starts writes its profile, and every line
# of the extension's own code must have run. The crates it reaches by path
# are the main workspace's, whose own suite holds them to every line
# (coverage.sh), so they are left out here. It builds the extension once
# more, so `check` leaves it out and CI runs it as a tier of its own. It
# needs what vectors needs, and cargo-llvm-cov.
#
# mutants is every mutant of the extension, made in place, each the library
# built again and that suite run with it, as php.yml's mutants tier and
# whole.yml's nightly share make them (kit-mutants.sh), with the skips of
# bindings/php/.cargo/mutants.toml. Each test runs under a bound of memory
# (bounded.sh), which the PHP it starts is held to as well. It rewrites the
# sources while it runs, so `check` leaves it out. It needs what vectors
# needs, and cargo-mutants.
set -euo pipefail

cd "$(dirname "$0")/../.."

# shellcheck source=../../bindings/php/toolchain.sh
. bindings/php/toolchain.sh
finds_libclang
manifest=(--manifest-path bindings/php/Cargo.toml)

step() {
  local name="$1"
  echo "php-ext: ${name}"
  case "$name" in
    # The extension's PHP, its stubs and its tests, formatted, and held to
    # the length of a line SonarCloud holds PHP to (tests/width.php), which
    # php-cs-fixer leaves alone.
    fmt)
      cargo fmt --check "${manifest[@]}"
      tools="$(bindings/php/tests/tools.sh)"
      php "${tools}/php-cs-fixer" check --config=bindings/php/tests/format.php --diff
      php bindings/php/tests/width.php bindings/php packages/php/lunarlight
      ;;
    analyse)
      tools="$(bindings/php/tests/tools.sh)"
      php "${tools}/phpstan" analyse --configuration=bindings/php/tests/phpstan.neon --memory-limit=1G --no-progress
      adapters="$(bindings/php/tests/tools.sh packages/php/lunarlight)"
      php "${adapters}/phpstan" analyse --configuration=packages/php/lunarlight/phpstan.neon --memory-limit=1G --no-progress
      ;;
    # The default features, which are every component, and all of them, so a
    # feature the default leaves out is read too.
    clippy)
      cargo clippy "${manifest[@]}" --all-targets --locked -- -D warnings
      cargo clippy "${manifest[@]}" --all-targets --all-features --locked -- -D warnings
      ;;
    deny) (cd bindings/php && cargo deny --locked check bans licenses sources) ;;
    features) cargo hack clippy "${manifest[@]}" --each-feature --all-targets --locked -- -D warnings ;;
    vectors) cargo test "${manifest[@]}" --locked ;;
    coverage)
      cargo llvm-cov "${manifest[@]}" --locked --fail-under-lines 100 --show-missing-lines \
        --ignore-filename-regex "^${PWD}/(crates|bindings/bridge)/"
      ;;
    mutants) (cd bindings/php && ../../.github/scripts/kit-mutants.sh cargo mutants --in-place --no-shuffle) ;;
    check) for each in fmt clippy deny analyse vectors; do step "$each"; done ;;
    *)
      echo "php-ext: there is no step ${name}" >&2
      exit 2
      ;;
  esac
}

if [[ "$#" -eq 0 ]]; then
  set -- check
fi
for each in "$@"; do
  step "$each"
done
