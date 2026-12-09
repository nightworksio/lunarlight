#!/usr/bin/env bash
# Checks the PHP packages given, each with run.sh's `check`, every package
# and step even after one fails, and fails naming each that did. A package
# GUARDED names runs every step but `guard`, whose modes CI runs as jobs of
# their own.
#
# usage: php-shard.sh <package>...
#        PACKAGES="<package> ..." php-shard.sh
set -euo pipefail

cd "$(dirname "$0")/../.."
if [[ "$#" -eq 0 ]]; then
  read -r -a given <<<"${PACKAGES:?name the packages}"
  set -- "${given[@]}"
fi

failed=()
for package in "$@"; do
  steps=(check)
  if [[ " ${GUARDED:-} " == *" ${package} "* ]]; then
    steps=(format analyse test mutants)
  fi
  for step in "${steps[@]}"; do
    packages/php/tools/run.sh "$package" "$step" || failed+=("${package} ${step}")
  done
done
if [[ "${#failed[@]}" -gt 0 ]]; then
  printf '::error::php: %s failed\n' "${failed[@]}"
  exit 1
fi
