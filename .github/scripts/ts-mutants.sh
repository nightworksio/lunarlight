#!/usr/bin/env bash
# Stryker over the TypeScript packages, as packages/ts/stryker.config.js
# says: every mutant, or with a BASE, those of the lines changed since it in
# what the configuration mutates, as mutants.sh takes the crates' and run.sh
# the PHP packages'. CI gives a push the last commit where this job passed
# (green-base.sh), and runs every mutant nightly. Where no line that can be
# mutated changed, it says so and passes.
#
#   ts-mutants.sh [<base>]
#   ts-mutants.sh --ranges < diff   the files and lines a `git diff -U0` changed,
#                                   as Stryker's --mutate takes them
set -euo pipefail

# Each changed file of packages/ts/<package>/src, and tools/vectors.ts, with
# the lines the diff on stdin adds, as `<file>:<first>-<last>` relative to
# packages/ts, comma separated.
ranges() {
  awk '
    /^\+\+\+ / {
      file = substr($2, 3)
      keep = (file ~ /^packages\/ts\/[^\/]+\/src\/.*\.ts$/ || file == "packages/ts/tools/vectors.ts")
      sub(/^packages\/ts\//, "", file)
      next
    }
    /^@@ / && keep {
      split($3, added, ",")
      first = substr(added[1], 2)
      count = (2 in added) ? added[2] : 1
      if (count > 0) {
        printf "%s%s:%d-%d", (n++ ? "," : ""), file, first, first + count - 1
      }
    }
  '
}

if [[ "${1:-}" == --ranges ]]; then
  ranges
  exit
fi

cd "$(dirname "$0")/../.."

if [[ -z "${1:-}" ]]; then
  exec pnpm --dir packages/ts run mutants
fi
mutate="$(git diff -U0 "$1" HEAD -- packages/ts | ranges)"
if [[ -z "$mutate" ]]; then
  echo "ts-mutants: no line Stryker mutates changed since $1, so there is no mutant to take"
  exit 0
fi
echo "ts-mutants: ${mutate}"
exec pnpm --dir packages/ts exec stryker run --mutate "$mutate"
