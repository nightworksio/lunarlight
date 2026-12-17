#!/usr/bin/env bash
# Usage: mutants.sh [--host | --wasm] [<package>] [<cargo-mutants arguments>]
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
#
# The files .cargo/mutants-wasm.toml lists compile for wasm32-unknown-unknown
# alone. The host's run leaves them out, and a run of each crate's own
# mutates them and nothing else, its mutants tested as the list says: built
# for that target with the crate's `wasm_bindgen_test`s run in Node, or by
# its tests that build it into a Worker and run it inside workerd. Such a
# run writes its outcomes into mutants.out/<package>/mutants.out, below the
# host's, where the kit's ledger reads every outcome a shard keeps. A crate
# with no mutant taken sets nothing up; one with mutants builds the
# wasm-bindgen of the version in Cargo.lock where the one on the PATH is
# another (wasm-bindgen.sh), and needs node. `--host` and `--wasm` take one
# of the two alone, as whole.yml deals each over shards of its own. Every
# run is made, and the first that fails is the answer.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
cd "${here}/../.."

side=both
case "${1:-}" in
  --host) side=host; shift ;;
  --wasm) side=wasm; shift ;;
esac
package=""
if [[ "$#" -gt 0 && "$1" != -* ]]; then
  package="$1"
  shift
fi
listing=false
for argument in "$@"; do
  case "$argument" in --list | --list-files) listing=true ;; esac
done

export NEXTEST_PROFILE=mutants
status=0

if [[ "$side" != wasm ]]; then
  target=(--workspace)
  if [[ -n "$package" ]]; then
    target=(--package "$package")
  fi
  wasm=()
  while IFS= read -r file; do
    wasm+=(--exclude "$file")
  done < <(python3 "${here}/mutants-wasm.py" files)
  "${here}/kit-mutants.sh" cargo mutants "${target[@]}" ${wasm[@]+"${wasm[@]}"} --no-shuffle "$@" || status=$?
fi

if [[ "$side" != host ]]; then
  crates="$(python3 "${here}/mutants-wasm.py" crates)"
  while read -r crate tests; do
    if [[ -n "$package" && "$package" != "$crate" ]]; then
      continue
    fi
    run=(cargo mutants --package "$crate" --no-shuffle)
    while IFS= read -r file; do
      run+=(--file "$file")
    done < <(python3 "${here}/mutants-wasm.py" files "$crate")
    case "$tests" in
      # cargo runs each test binary of the target through its runner, which
      # nextest does not for this one.
      node) run+=(--test-tool cargo --cargo-arg=--target=wasm32-unknown-unknown) ;;
      workerd) run+=(--cargo-test-arg=--run-ignored --cargo-test-arg=only) ;;
    esac
    if "$listing"; then
      "${here}/kit-mutants.sh" "${run[@]}" "$@" || status=$?
      continue
    fi
    if ! taken="$("${here}/kit-mutants.sh" "${run[@]}" "$@" --list)"; then
      status=1
      continue
    fi
    if [[ -z "$taken" ]]; then
      echo "mutants: no mutant of ${crate} is taken" >&2
      continue
    fi
    command -v node >/dev/null || { echo "mutants: ${crate}'s mutants are tested in node, which is missing" >&2; exit 1; }
    "${here}/wasm-bindgen.sh" --install
    case "$tests" in
      node) export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER="${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER:-wasm-bindgen-test-runner}" ;;
      workerd) LUNARLIGHT_MINIFLARE="$("${here}/miniflare.sh")"; export LUNARLIGHT_MINIFLARE ;;
    esac
    mkdir -p "mutants.out/${crate}"
    "${here}/kit-mutants.sh" "${run[@]}" --output "mutants.out/${crate}" "$@" || status=$?
  done <<<"$crates"
fi

exit "$status"
