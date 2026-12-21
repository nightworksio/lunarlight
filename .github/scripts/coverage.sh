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
# export are merged over every instance, so the floor is read from them, by
# kit-coverage.py, which lunarlight-check coverage reads a project's with.
#
# Arguments are handed to cargo llvm-cov, so `coverage.sh -p <crate>` and
# `coverage.sh --exclude <crate>` measure a part of the workspace.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
cd "${here}/../.." || exit 1

if [[ "$#" -eq 0 ]]; then
  set -- --workspace
elif [[ "$1" == --exclude ]]; then
  set -- --workspace "$@"
fi

rm -f lcov.info
# The report reads every test binary the target directory holds. One an
# earlier run left of other sources, as a restored cache does where only a
# part of the workspace is measured, names lines of files that have changed
# since, which no test then runs. What the dependencies built is kept.
cargo llvm-cov clean --workspace || exit 1
cargo llvm-cov nextest "$@" --all-features --locked --profile ci --lcov --output-path lcov.info || exit 1

# The floor, which names each line no instance runs when it is not met.
python3 "${here}/kit-coverage.py" lcov.info 100 && exit 0

# The whole report in coverage.txt, with every instance of each function,
# so that a reader sees which instance runs what.
cargo llvm-cov report --text --show-instantiations --output-path coverage.txt
exit 1
