#!/usr/bin/env bash
# Usage: mutants.sh [<package>] [<cargo-mutants arguments>]
#
# Mutation testing, as .cargo/mutants.toml configures it: every mutant
# cargo-mutants can make of the workspace, or of one package, and the suite
# run against each. A mutant no test notices fails the run, and so does one
# whose tests time out. A workspace or a package with nothing to mutate
# passes, saying so: a crate that is still a stub has no mutant.
#
# A pull request's run takes the mutants of its diff against its base (EVENT,
# BASE); any other run, and a run on a developer's machine, takes every one.
# CI deals the workspace's mutants over its shards with `--shard`.
set -euo pipefail

cd "$(dirname "$0")/../.."

target=(--workspace)
if [[ "$#" -gt 0 && "$1" != -* ]]; then
  target=(--package "$1")
  shift
fi

scope=()
if [[ "${EVENT:-}" == pull_request ]]; then
  git diff "$(git merge-base "${BASE:?BASE is the commit the pull request is made against}" HEAD)" HEAD \
    > "${RUNNER_TEMP:?}/change.diff"
  scope=(--in-diff "${RUNNER_TEMP}/change.diff")
fi

cargo mutants "${target[@]}" --no-shuffle ${scope[@]+"${scope[@]}"} "$@"
