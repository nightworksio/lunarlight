#!/usr/bin/env bash
# The gates of lunarlight-egress-fastly. It is a workspace of its own under
# standalone/, because Fastly's library brings second versions of crates the
# main workspace holds one of, so no gate of the main workspace reaches it.
# Each step runs from inside it, by its own rustfmt.toml, clippy.toml,
# deny.toml and .cargo/ configuration, on the toolchain rust-toolchain.toml
# pins. Its advisories are advisories.sh's, which reads every lockfile.
#
# usage: egress-fastly.sh [<step>...]
#   fmt clippy deny test coverage viceroy mutants, in the order given.
#   `check`, the default, is every step but mutants.
#
# clippy and viceroy need the wasm32-wasip1 target, which is the one a
# Compute service runs on. viceroy needs the Viceroy install-tool.sh pins
# on the PATH: .cargo/config.toml makes it the runner of that target, so the
# tests of src/error.rs run in it, and then the suite of every host that
# connects by itself runs in it against tests/hosted/service.mjs of
# lunarlight-egress, which needs node (tests/viceroy.mjs).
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

cd "$(dirname "$0")/../../standalone/lunarlight-egress-fastly"

viceroy_wanted="$(../../.github/scripts/install-tool.sh --version viceroy)"

step() {
  local name="$1"
  echo "egress-fastly: ${name}"
  case "$name" in
    # `--all` would reach the crates of the main workspace it depends on by
    # path, which the main workspace's own gate holds.
    fmt) cargo fmt --check ;;
    clippy)
      cargo clippy --all-targets --locked -- -D warnings
      cargo clippy --all-targets --locked --target wasm32-wasip1 -- -D warnings
      ;;
    deny) cargo deny --locked check bans licenses sources ;;
    test) cargo nextest run --locked ;;
    coverage) cargo llvm-cov nextest --locked --fail-under-lines 100 --show-missing-lines ;;
    viceroy)
      found="$(viceroy --version 2>/dev/null | awk '{ print $2 }' || true)"
      if [[ "$found" != "$viceroy_wanted" ]]; then
        echo "egress-fastly: the tests run in Viceroy ${viceroy_wanted}, and the one on the PATH is ${found:-missing}" >&2
        exit 1
      fi
      cargo test --locked --lib --target wasm32-wasip1
      cargo nextest run --locked --run-ignored only --test conformance
      ;;
    mutants) NEXTEST_PROFILE=mutants ../../.github/scripts/bounded.sh cargo mutants --in-place --no-shuffle ;;
    check) for each in fmt clippy deny test coverage viceroy; do step "$each"; done ;;
    *)
      echo "egress-fastly: there is no step ${name}" >&2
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
