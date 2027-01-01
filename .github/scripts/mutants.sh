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
# or wasm32-wasip2 alone. The host's run leaves them out, and a run of each
# crate's own mutates them and nothing else, its mutants tested as the list
# says: built for wasm32-unknown-unknown with the crate's
# `wasm_bindgen_test`s run in Node, or by its tests that are ignored unless
# asked for, which build it for its target and run it in its host. Such a
# run writes its outcomes into mutants.out/<package>/mutants.out, below the
# host's, where the kit's ledger reads every outcome a shard keeps. A crate
# with no mutant taken sets nothing up. One with mutants installs what its
# host needs where it is missing: the pinned build of each tool
# (install-tool.sh), the wasm-bindgen of the version in Cargo.lock
# (wasm-bindgen.sh) and the TypeScript packages' dependencies. Spin's are
# tested over the Postgres server LUNARLIGHT_TEST_POSTGRES names, or one
# started in Docker from the image adapters.yml's spin job runs, for the run
# alone. `--host` and `--wasm` take one of the two alone, as whole.yml
# deals each over shards of its own. Every run is made, and the first that
# fails is the answer. A run whose unmutated tree fails its tests is named,
# and the mutants it took are written beside its outcomes, so the ledger
# says each was left for its baseline rather than unreported, once for the
# run, with the job that ran the same tests as they are and tells which
# failed.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
cd "${here}/../.."

side=both
case "${1:-}" in
  --host) side=host; shift ;;
  --wasm) side=wasm; shift ;;
  # Anything else is the package or cargo-mutants' own, read below.
  *) ;;
esac
package=""
if [[ "$#" -gt 0 && "$1" != -* ]]; then
  package="$1"
  shift
fi
listing=false
for argument in "$@"; do
  case "$argument" in
    --list | --list-files) listing=true ;;
    *) ;;
  esac
done

export NEXTEST_PROFILE=mutants
status=0

# cargo-mutants' answer where the unmutated tree fails its tests, and no
# mutant is tested.
BASELINE_FAILED=4

# Says of a run that tested nothing because its unmutated tree failed its
# tests which run it was and where its baseline's log is, and writes the
# mutants it took, `taken`, to baseline-failed.txt beside its outcomes in
# `out`, so kit-ledger.py says each was left for its baseline. Why is in
# baseline-said.txt, that `job` tells which test failed, on a line for each
# mutant, before a tab and its name.
untested() {
  local who="$1" out="$2" taken="$3" job="$4" name said
  echo "mutants: the unmutated tree of ${who} fails its tests, so none of its mutants is tested: ${out}/log/baseline.log says why" >&2
  mkdir -p "$out"
  printf '%s\n' "$taken" >"${out}/baseline-failed.txt"
  said="the unmutated tree of ${who} fails its tests, and the job \`${job}\` tells which"
  while IFS= read -r name; do
    printf '%s\t%s\n' "$said" "$name"
  done <<<"$taken" >"${out}/baseline-said.txt"
}

if [[ "$side" != wasm ]]; then
  target=(--workspace)
  if [[ -n "$package" ]]; then
    target=(--package "$package")
  fi
  wasm=()
  while IFS= read -r file; do
    wasm+=(--exclude "$file")
  done < <(python3 "${here}/mutants-wasm.py" files)
  host=(cargo mutants "${target[@]}" ${wasm[@]+"${wasm[@]}"} --no-shuffle)
  code=0
  "${here}/kit-mutants.sh" "${host[@]}" "$@" || code=$?
  if [[ "$code" -eq "$BASELINE_FAILED" ]] && ! "$listing"; then
    untested "the host's run" mutants.out "$("${here}/kit-mutants.sh" "${host[@]}" "$@" --list || true)" "rust / test"
  fi
  [[ "$status" -ne 0 ]] || status="$code"
fi

# Each command named, installed where it is missing, as install-tool.sh pins
# it.
needs() {
  local tool
  for tool in "$@"; do
    command -v "$tool" >/dev/null || "${here}/install-tool.sh" "$tool" >&2
  done
}

# Spin's cron trigger, a plugin of Spin's own, installed where Spin is.
cron() {
  spin plugins list --installed 2>/dev/null | grep -q '^trigger-cron ' && return
  "${here}/install-tool.sh" spin-trigger-cron >&2
  spin plugins install --file "${HOME}/.cargo/bin/spin-trigger-cron" --yes >&2
}

# The image of adapters.yml's spin job, which test_mutants_wasm.py holds this to.
POSTGRES=postgres:17-alpine@sha256:84962f84a57fd2e6333de040999ad81cb6497e10bbf428579955fec06c5db325
server=""
trap 'if [[ -n "$server" ]]; then docker stop "$server" >/dev/null || true; fi' EXIT

# A Postgres server that trusts every login on loopback, for this run
# alone, where LUNARLIGHT_TEST_POSTGRES names none.
postgres() {
  [[ -n "${LUNARLIGHT_TEST_POSTGRES:-}" || -n "$server" ]] && return
  command -v docker >/dev/null || {
    echo "mutants: ${crate}'s mutants are tested over a Postgres server: set LUNARLIGHT_TEST_POSTGRES, or have docker" >&2
    exit 1
  }
  server="$(docker run --detach --rm --env POSTGRES_HOST_AUTH_METHOD=trust --publish 127.0.0.1::5432 "$POSTGRES")"
  local tries=0
  until docker exec "$server" pg_isready --username postgres --host 127.0.0.1 >/dev/null 2>&1; do
    tries=$((tries + 1))
    if [[ "$tries" -gt 60 ]]; then
      echo "mutants: the Postgres server did not start" >&2
      exit 1
    fi
    sleep 1
  done
  local port
  port="$(docker port "$server" 5432/tcp | head -n 1)"
  export LUNARLIGHT_TEST_POSTGRES="postgres://postgres@localhost:${port##*:}/postgres?sslmode=disable"
}

if [[ "$side" != host ]]; then
  crates="$(python3 "${here}/mutants-wasm.py" crates)"
  while read -r crate tests others; do
    if [[ -n "$package" && "$package" != "$crate" ]]; then
      continue
    fi
    run=(cargo mutants --package "$crate" --no-shuffle)
    while IFS= read -r file; do
      run+=(--file "$file")
    done < <(python3 "${here}/mutants-wasm.py" files "$crate")
    # The crates whose tests are run for this one's mutants are named to
    # cargo itself, for every build and test. cargo-mutants 27 runs the
    # unmutated tree's tests in the mutated crate alone, whatever
    # `--test-package` says, so a crate of glue with no ignored test of its
    # own would fail that baseline with no test to run, and its mutants
    # would go untested.
    if [[ -n "$others" ]]; then
      IFS=, read -r -a tested <<<"$others"
      for other in "${tested[@]}"; do
        run+=("--cargo-arg=--package=${other}")
      done
    fi
    case "$tests" in
      # cargo runs each test binary of the target through its runner, which
      # nextest does not for this one.
      node) run+=(--test-tool cargo --cargo-arg=--target=wasm32-unknown-unknown) ;;
      *) run+=(--cargo-test-arg=--run-ignored --cargo-test-arg=only) ;;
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
    case "$tests" in
      deno) ;;
      *) command -v node >/dev/null || { echo "mutants: ${crate}'s mutants are tested by node, which is missing" >&2; exit 1; } ;;
    esac
    case "$tests" in
      node)
        "${here}/wasm-bindgen.sh" --install
        export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER="${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER:-wasm-bindgen-test-runner}"
        ;;
      workerd)
        "${here}/wasm-bindgen.sh" --install
        LUNARLIGHT_MINIFLARE="${LUNARLIGHT_MINIFLARE:-$("${here}/miniflare.sh")}"
        export LUNARLIGHT_MINIFLARE
        needs deno bun
        ;;
      deno)
        "${here}/wasm-bindgen.sh" --install
        needs deno
        ;;
      wasmtime) needs wasmtime wac ;;
      # Spin's pooling allocator maps a pool of a thousand writable stacks,
      # 2 GiB, as it starts. The Spin a test starts holds the test's bound
      # of memory (bounded.sh), which that pool alone exceeds, so it would
      # end before it serves; without the pool it maps each stack as it
      # needs one.
      spin)
        needs spin
        cron
        postgres
        export SPIN_WASMTIME_POOLING=0
        ;;
      vectors)
        "${here}/wasm-bindgen.sh" --install
        needs pnpm wasm-opt
        [[ -d packages/ts/node_modules ]] || pnpm --dir packages/ts install --frozen-lockfile >&2
        ;;
      # mutants-wasm.py refuses a list that names tests of any other kind.
      *) ;;
    esac
    mkdir -p "mutants.out/${crate}"
    code=0
    "${here}/kit-mutants.sh" "${run[@]}" --output "mutants.out/${crate}" "$@" || code=$?
    if [[ "$code" -eq "$BASELINE_FAILED" ]]; then
      untested "${crate}, tested by ${tests}," "mutants.out/${crate}/mutants.out" "$taken" \
        "$(python3 "${here}/mutants-wasm.py" job "$tests")"
    fi
    [[ "$status" -ne 0 ]] || status="$code"
  done <<<"$crates"
fi

exit "$status"
