#!/usr/bin/env bash
# Every line of the workspace is run by the suite: the floor is 100% of
# lines, over every crate, the architecture tooling and its binary included.
# Nothing is excluded, and every feature is on, so the code behind a feature
# that is off by default is held to the floor too. A crate that is a
# stub has no line to miss, and
# a crate that cannot be run where the suite runs is excluded here, by name,
# with the reason beside it.
#
# A line is run when any instance of its function runs it. A function that
# is compiled more than once (a generic function per instance, and every
# function once for the unit tests and once for the integration tests) is
# counted by llvm-cov's summary, and so by `--fail-under-lines`, by its
# best-covered instance alone: a line that only another instance runs is
# missed there, though the suite runs it. The line counts of the lcov
# export are merged over every instance, so the floor is read from them.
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

missed="$(mktemp)"
trap 'rm -f "$missed"' EXIT
rm -f lcov.info
cargo llvm-cov nextest "$@" --all-features --locked --profile ci --lcov --output-path lcov.info || exit 1

# `DA:<line>,<count>` is a line and how often any instance ran it. A report
# with no line in it is no proof that every line ran.
awk -F'[:,]' -v root="$PWD/" '
  /^SF:/ { file = substr($0, 4); if (index(file, root) == 1) file = substr(file, length(root) + 1) }
  /^DA:/ { lines++; if ($3 == 0) { missed++; print file ":" $2 } }
  END {
    if (lines == 0) { print "coverage: the report holds no line"; exit 1 }
    printf "coverage: %d of %d lines run by some instance\n", lines - missed, lines
    exit missed > 0
  }
' lcov.info > "$missed"
status=$?
if [[ "$status" -eq 0 ]]; then
  cat "$missed"
  exit 0
fi

# Each missed line, and the whole report in coverage.txt, with every
# instance of each function, so that a reader sees which instance runs what.
echo
echo "coverage: the floor is 100% of lines. Each line no instance runs:"
cat "$missed"
cargo llvm-cov report --text --show-instantiations --output-path coverage.txt
exit 1
