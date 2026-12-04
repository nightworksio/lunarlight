#!/usr/bin/env bash
# Every line of the workspace is run by the suite: the floor is 100% of
# lines, over every crate, the architecture tooling and its binary included.
# Nothing is excluded, and every feature is on, so the code behind a feature
# that is off by default is held to the floor too. A crate that is still a
# stub has no line to miss, and
# a crate that cannot be run where the suite runs is excluded here, by name,
# with the reason beside it.
#
# Arguments are handed to cargo llvm-cov, so `coverage.sh -p <crate>` and
# `coverage.sh --exclude <crate>` measure a part of the workspace.
set -uo pipefail

cd "$(dirname "$0")/../.." || exit 1

if [[ "$#" -eq 0 ]]; then
  set -- --workspace
elif [[ "$1" == --exclude ]]; then
  set -- --workspace "$@"
fi

if cargo llvm-cov nextest "$@" --all-features --locked --profile ci --fail-under-lines 100 --show-missing-lines; then
  exit 0
fi

# The report counts a function that is compiled more than once (a generic
# function per instance, and every function once for the unit tests and once
# for the integration tests) by its best-covered instance alone, so a line
# only another instance runs is missed, and `--show-missing-lines` does not
# name it. What follows names every line an instance misses, and the
# instance, for each file the report counts a missed line in. The whole
# report is left in coverage.txt.
echo
echo "coverage: the floor is 100% of lines. Each line an instance misses, in the files that fall short:"
cargo llvm-cov report --text --show-instantiations --output-path coverage.txt
cargo llvm-cov report --summary-only \
  | awk 'NF > 9 && $9 ~ /^[1-9]/ && $1 != "TOTAL" { print $1 }' \
  | while read -r file; do
      awk -F'|' -v want="${file}" '
        /^\/.*\.rs:$/ { inside = index($0, "/" want ":") > 0 }
        inside && /^ *\| [^ |].*:$/ { instance = $0 }
        inside && /^ *\| *[0-9]+\| *0\|/ { print want ":" $2+0 "  in " instance }
      ' coverage.txt | sort -u
    done
exit 1
