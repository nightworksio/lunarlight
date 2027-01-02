#!/usr/bin/env bash
# The gates of a workspace of its own under standalone/, by the name of its
# directory. Each is a workspace of its own because Fastly's library brings
# second versions of crates the main workspace holds one of, so no gate of
# the main workspace reaches it. lunarlight-arch's table lists them
# (`cargo run -p lunarlight-arch -- standalone`), and CI runs these gates in
# a job for each it lists. Each step runs from inside the workspace, by its
# own rustfmt.toml, clippy.toml, deny.toml and .cargo/ configuration, on the
# toolchain rust-toolchain.toml pins. Its advisories are advisories.sh's,
# which reads every lockfile.
#
# usage: standalone.sh <name> [<step>...]
#   fmt clippy deny test coverage viceroy mutants, in the order given.
#   `check`, the default, is every step but mutants.
#
# No step needs the one before it, so each runs whatever another said, and so
# does each check within one; the run ends red with a list of those that
# failed (steps.sh).
#
# clippy and viceroy need the wasm32-wasip1 target, which is the one a
# Compute service runs on. viceroy needs the Viceroy install-tool.sh pins
# on the PATH, the version the crates' documentation describes: each
# workspace's .cargo/config.toml makes it the runner of that target, so the
# tests of its library run in it. A workspace may run more there, which
# `hosted` below names by the workspace: egress-fastly runs the suite of
# every host that connects by itself, built into a Compute program, against
# tests/hosted/service.mjs of lunarlight-egress, and moth-fastly serves its
# example service and asks it over HTTP (tests/viceroy.mjs), and serves the
# application every host is held to and asks it the shared suite of
# vectors/moth/hosts/ (tests/conformance.mjs), and store-fastly-kv serves
# its race example over a local KV store and runs tests/service.rs against
# it, its writers one at a time (tests/viceroy.mjs, which says why); each
# needs node, and the last curl.
#
# The suite, its coverage and its mutants are of every feature, and the tests
# viceroy runs of those on by default.
#
# The suite runs under nextest's default profile, and mutants under the
# workspace's `mutants` one (its .config/nextest.toml), which ends a run at
# its first failing test, so a mutant that one test catches and that makes
# another loop is caught and not timed out, and under a bound of memory
# for each test (bounded.sh). mutants runs in place, because
# tests/rules.rs reads files of the main workspace that a copy elsewhere
# lacks. It rewrites the sources while it runs, so `check` leaves it out
# and CI runs it.
set -euo pipefail

name="${1:?usage: standalone.sh <name> [<step>...]}"
shift
root="$(cd "$(dirname "$0")/../.." && pwd)"
if [[ "$name" == */* || ! -f "${root}/standalone/${name}/Cargo.toml" ]]; then
  echo "standalone: there is no workspace standalone/${name}" >&2
  exit 2
fi
# shellcheck source=steps.sh
. "${root}/.github/scripts/steps.sh"
cd "${root}/standalone/${name}"

viceroy_wanted="$(../../.github/scripts/install-tool.sh --version viceroy)"

# What ends a script whose host never answers, as `conforms_in_node!` has it.
limited=../../crates/lunarlight-testkit/node/limited.mjs

# What a workspace runs in Viceroy beside its library's tests, by its name.
hosted() {
  case "$name" in
    lunarlight-egress-fastly) try "viceroy, the suite of every host" cargo nextest run --locked --no-fail-fast --run-ignored only --test conformance ;;
    lunarlight-moth-fastly)
      try "viceroy, the example service" node "$limited" tests/viceroy.mjs
      try "viceroy, the suite of every host" node "$limited" tests/conformance.mjs
      ;;
    # 6,400 requests, one at a time, each to a program Viceroy starts anew.
    lunarlight-store-fastly-kv) try "viceroy, the race" node "$limited" --within=180,600 tests/viceroy.mjs ;;
    *) ;;
  esac
}

# Whether the Viceroy on the PATH is the one the tests run in.
viceroy_held() {
  local found
  found="$(viceroy --version 2>/dev/null | awk '{ print $2 }' || true)"
  if [[ "$found" != "$viceroy_wanted" ]]; then
    echo "standalone ${name}: the tests run in Viceroy ${viceroy_wanted}, and the one on the PATH is ${found:-missing}" >&2
    return 1
  fi
}

step() {
  local each="$1"
  echo "standalone ${name}: ${each}"
  case "$each" in
    # `--all` would reach the crates of the main workspace it depends on by
    # path, which the main workspace's own gate holds.
    fmt) try fmt cargo fmt --check ;;
    clippy)
      try clippy cargo clippy --all-targets --all-features --locked --keep-going -- -D warnings
      try "clippy for wasm32-wasip1" cargo clippy --all-targets --all-features --locked --keep-going --target wasm32-wasip1 -- -D warnings
      ;;
    deny) try deny cargo deny --locked check bans licenses sources ;;
    test) try test cargo nextest run --all-features --locked --no-fail-fast ;;
    coverage) try coverage cargo llvm-cov nextest --all-features --locked --fail-under-lines 100 --show-missing-lines ;;
    viceroy)
      if viceroy_held; then
        try "viceroy, the library's tests" cargo test --locked --lib --target wasm32-wasip1
        hosted
      else
        failed+=(viceroy)
      fi
      ;;
    mutants) try mutants env NEXTEST_PROFILE=mutants ../../.github/scripts/bounded.sh cargo mutants --in-place --no-shuffle ;;
    check) for one in fmt clippy deny test coverage viceroy; do step "$one"; done ;;
    *)
      echo "standalone ${name}: there is no step ${each}" >&2
      exit 2
      ;;
  esac
}

if [[ "$#" -eq 0 ]]; then
  set -- check
fi
for each in "$@"; do
  step "$each"
done
tried "standalone ${name}"
