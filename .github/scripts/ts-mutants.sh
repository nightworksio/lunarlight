#!/usr/bin/env bash
# Stryker over the TypeScript packages, as packages/ts/stryker.config.js
# says: every mutant, or with a BASE, those of the lines changed since it in
# what the configuration mutates, as mutants.sh takes the crates' and run.sh
# the PHP packages'. CI gives a push the last commit where this job passed
# (green-base.sh), and runs every mutant over a week of nights (whole.py).
# Where no line that can be
# mutated changed, it says so and passes.
#
# Every mutant is more than one job can test, so CI runs it in shards:
# SHARD of SHARDS, 0 of 1 where they are unset, takes the files ts-shards.py
# gives that shard, and of a change, the lines on them. A shard with no
# such line says so and passes.
#
# Stryker runs under kit-stryker.sh, so a mutant whose tests time out runs
# again alone, and fails the shard where it then survives.
#
#   ts-mutants.sh [<base>]
#   ts-mutants.sh --plan [<base>]   the shards with a line to mutate, a JSON
#                                   list, which the kit's matrix runs
#   ts-mutants.sh --ranges < diff   the files and lines a `git diff -U0` changed,
#                                   as Stryker's --mutate takes them
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
shard="${SHARD:-0}"
shards="${SHARDS:-1}"

# Each changed file of packages/ts/<package>/src, and tools/vectors.ts, with
# the lines the diff on stdin adds, as `<file>:<first>-<last>` relative to
# packages/ts, comma separated, as kit-diff.sh reads any diff.
ranges() {
  "${here}/kit-diff.sh" --ranges packages/ts/ '^([^/]+/src/.*[.]ts|tools/vectors[.]ts)$'
}

if [[ "${1:-}" == --ranges ]]; then
  ranges
  exit
fi
plan=""
if [[ "${1:-}" == --plan ]]; then
  plan=yes
  shift
fi

cd "${here}/../.."

if [[ -z "${1:-}" ]]; then
  if [[ -n "$plan" ]]; then
    exec python3 "${here}/ts-shards.py" plan "$shards"
  fi
  if [[ "$shards" == 1 ]]; then
    cd packages/ts
    exec "${here}/kit-stryker.sh"
  fi
  mutate="$(python3 "${here}/ts-shards.py" files "$shard" "$shards")"
  if [[ -z "$mutate" ]]; then
    echo "ts-mutants: shard ${shard} of ${shards} has no file to mutate"
    exit 0
  fi
else
  changed="$(git diff -U0 "$1" HEAD -- packages/ts | ranges)"
  if [[ -n "$plan" ]]; then
    printf '%s' "$changed" | python3 "${here}/ts-shards.py" plan "$shards" -
    exit
  fi
  mutate="$(printf '%s' "$changed" | python3 "${here}/ts-shards.py" ranges "$shard" "$shards")"
  if [[ -z "$mutate" ]]; then
    echo "ts-mutants: no line Stryker mutates in shard ${shard} of ${shards} changed since $1, so there is no mutant to take"
    exit 0
  fi
fi
echo "ts-mutants: shard ${shard} of ${shards}: ${mutate}"
cd packages/ts
exec "${here}/kit-stryker.sh" --mutate "$mutate"
