#!/usr/bin/env bash
# The gates of ext-lunarlight. It is a workspace of its own under
# bindings/php, because it builds against a PHP with php-config and against
# libclang, which no gate of the main workspace asks a machine to have. So
# no gate of the main workspace reaches it, and each step here runs from
# inside it, by the main workspace's rustfmt.toml and clippy.toml, which are
# found above it, and its own deny.toml. Its advisories are advisories.sh's,
# which reads every lockfile.
#
# usage: php-ext.sh [<step>...]
#   fmt clippy deny vectors features, in the order given.
#   `check`, the default, is every step but features.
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
    # The extension's PHP, its stub and its tests, held to the length of a
    # line the packages are held to (packages/php/tools/width.php).
    fmt)
      cargo fmt --check "${manifest[@]}"
      php packages/php/tools/width.php bindings/php
      ;;
    # The default features, which are every component, and all of them, the
    # guard among them.
    clippy)
      cargo clippy "${manifest[@]}" --all-targets --locked -- -D warnings
      cargo clippy "${manifest[@]}" --all-targets --all-features --locked -- -D warnings
      ;;
    deny) (cd bindings/php && cargo deny --locked check bans licenses sources) ;;
    features) cargo hack clippy "${manifest[@]}" --each-feature --all-targets --locked -- -D warnings ;;
    vectors) cargo test "${manifest[@]}" --locked ;;
    check) for each in fmt clippy deny vectors; do step "$each"; done ;;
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
