#!/usr/bin/env bash
# Runs the tests of the crates that are glue to a host of their own, once
# and as they are, inside that host: the crates .cargo/mutants-wasm.toml
# lists for it, whose mutants are tested by the same tests. A crate added
# there is run here without being named again. A test that fails is told
# here, by its name, and the mutation run names this one (mutants.sh).
#
#   node   the `wasm_bindgen_test`s, built for wasm32-unknown-unknown and run
#          in Node by the wasm-bindgen-test-runner of the version in
#          Cargo.lock
#   deno   a module run in Deno, which that wasm-bindgen binds
#   spin   a component served by Spin with its cron trigger, over the
#          Postgres server LUNARLIGHT_TEST_POSTGRES names
#
# workerd.sh and wasmtime.sh run those of the other hosts, and vectors/run.sh
# the engines' module. test_hosted.py holds each host to a job of CI.
#
# usage: hosted.sh <node|deno|spin> [--install]
#   --install   install the wasm-bindgen of the right version where it is not
#               the one on the PATH, rather than fail and say so
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
cd "${here}/../.."

host="${1:-}"
case "$host" in
  node | deno | spin) shift ;;
  *)
    echo "usage: hosted.sh <node|deno|spin> [--install]" >&2
    exit 2
    ;;
esac

crates="$(python3 "${here}/mutants-wasm.py" tested "$host")"
if [[ -z "$crates" ]]; then
  echo "hosted: .cargo/mutants-wasm.toml lists no crate for ${host}, so nothing would be run" >&2
  exit 1
fi
if [[ "$host" != spin ]]; then
  "${here}/wasm-bindgen.sh" "$@"
fi

if [[ "$host" == node ]]; then
  packages=()
  while IFS= read -r crate; do
    packages+=(-p "$crate")
  done <<<"$crates"
  echo "hosted: node, ${packages[*]}"
  # With the features and by the command the mutants are tested with, and on
  # the flags wasm.sh built the crates below these with. Every test is run,
  # whichever fails.
  RUSTFLAGS="-D warnings" CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner \
    cargo test --locked --all-features --no-fail-fast --target wasm32-unknown-unknown "${packages[@]}"
  exit
fi

# One crate after the other, each alone with its host, and every one of them.
failed=0
while IFS= read -r crate; do
  echo "hosted: ${host}, ${crate}"
  cargo nextest run --locked --no-fail-fast -p "$crate" --run-ignored only </dev/null || failed=1
done <<<"$crates"
exit "$failed"
