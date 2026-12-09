#!/usr/bin/env bash
# Usage: mutants.sh [<package>] [<cargo-mutants arguments>]
#
# Mutation testing, as .cargo/mutants.toml configures it: every mutant
# cargo-mutants can make of the workspace, or of one package, and the suite
# run against each. A mutant no test notices fails the run, and so does one
# whose tests time out. A workspace or a package with nothing to mutate
# passes, saying so: a crate that is a stub has no mutant.
#
# A pull request's run takes the mutants of its diff against its base, and a
# push's those of what it brought: the diff from the commit the branch was at
# before it (EVENT, BASE). A push whose earlier commit is not in the history,
# as after a forced one, takes every mutant, and so does any other run and a
# run on a developer's machine. CI deals the mutants over its shards with
# `--shard`.
#
# The suite runs under nextest's `mutants` profile (.config/nextest.toml),
# which ends a run at its first failing test, so a mutant that one test
# catches and that makes another loop is caught and not timed out.
set -euo pipefail

cd "$(dirname "$0")/../.."

target=(--workspace)
if [[ "$#" -gt 0 && "$1" != -* ]]; then
  target=(--package "$1")
  shift
fi

scope=()
from=""
case "${EVENT:-}" in
  pull_request)
    from="$(git merge-base "${BASE:?BASE is the commit the pull request is made against}" HEAD)"
    ;;
  push)
    if git cat-file -e "${BASE:?BASE is the commit the branch was at before the push}^{commit}" 2>/dev/null; then
      from="$BASE"
    else
      echo "mutants: ${BASE} is not a commit of this history, so every mutant is taken"
    fi
    ;;
  # Any other run, a nightly or a local one, takes every mutant.
  *) ;;
esac
if [[ -n "$from" ]]; then
  git diff "$from" HEAD > "${RUNNER_TEMP:?}/change.diff"
  scope=(--in-diff "${RUNNER_TEMP}/change.diff")
fi

export NEXTEST_PROFILE=mutants
cargo mutants "${target[@]}" --no-shuffle ${scope[@]+"${scope[@]}"} "$@"
