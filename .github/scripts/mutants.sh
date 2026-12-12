#!/usr/bin/env bash
# Usage: mutants.sh [<package>] [<cargo-mutants arguments>]
#
# Mutation testing, as .cargo/mutants.toml configures it: every mutant
# cargo-mutants can make of the workspace, or of one package, and the suite
# run against each. A mutant no test notices fails the run, and so does one
# whose tests time out. A workspace or a package with nothing to mutate
# passes, saying so: a crate that is a stub has no mutant.
#
# A pull request's run takes the mutants of its diff against its base. A
# push's run takes those kit-ledger.py chose, which MUTANTS_SELECTED names:
# what the push brought and what the pushes before it left unproven, as
# many as the shards test in their time; its bases job lists what the push
# brought with `--list`, from BASE, the commit of the last push that kept a
# ledger (kit-diff.sh, EVENT). A push whose BASE is not in the history takes
# every mutant, and so does any other run and a run on a developer's
# machine (kit-mutants.sh). The kit's bases job deals what a run takes
# over its shards, and MUTANTS_SELECTED names a shard's own (shards.py);
# whole.yml deals every mutant over its shards with `--shard`.
#
# The suite runs under nextest's `mutants` profile (.config/nextest.toml),
# which ends a run at its first failing test, so a mutant that one test
# catches and that makes another loop is caught and not timed out. Each
# test runs under a bound of memory (bounded.sh), so one that a mutant makes
# allocate without end fails, and the mutant is caught.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
cd "${here}/../.."

target=(--workspace)
if [[ "$#" -gt 0 && "$1" != -* ]]; then
  target=(--package "$1")
  shift
fi

export NEXTEST_PROFILE=mutants
exec "${here}/kit-mutants.sh" cargo mutants "${target[@]}" --no-shuffle "$@"
