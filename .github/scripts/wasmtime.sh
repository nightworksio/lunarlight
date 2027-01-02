#!/usr/bin/env bash
# Runs the tests that need a component host. An adapter for Spin builds
# its suite into a component for wasm32-wasip2 and serves it with wasmtime,
# through the interfaces Spin hosts too, in a test that is ignored unless it
# is asked for. Moth's host of `wasi:http` alone is asked the hosts' suite
# under `wasmtime serve`, the same way. The WIT component is composed with
# one that answers every vector through it, and the two are run.
#
# The crates are the ones that hold a `tests/wasmtime.mjs`, the script such
# a test hands to node, so the next adapter is run without being added here.
# An adapter whose suite needs more of the host than wasmtime has is served
# by Spin itself, in the spin job.
#
# It needs node, wasmtime, wac and the wasm32-wasip2 target.
#
# usage: wasmtime.sh [nextest arguments]
set -euo pipefail

cd "$(dirname "$0")/../.."

packages=()
for script in crates/*/tests/wasmtime.mjs; do
  [[ -f "$script" ]] || continue
  crate="${script#crates/}"
  packages+=(-p "${crate%%/*}")
done
for script in bindings/*/tests/wasmtime.mjs; do
  [[ -f "$script" ]] || continue
  binding="${script#bindings/}"
  packages+=(-p "lunarlight-${binding%%/*}")
done
if [[ "${#packages[@]}" -eq 0 ]]; then
  echo "wasmtime: no crate holds a tests/wasmtime.mjs, so nothing would be run" >&2
  exit 1
fi

echo "wasmtime: ${packages[*]}"
# One test at a time: each builds a component of its own, and would spend the
# time it has waiting for the lock of the build beside it.
cargo nextest run --locked --no-fail-fast "${packages[@]}" --run-ignored only --test-threads 1 "$@"
