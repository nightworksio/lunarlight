#!/usr/bin/env bash
# The WIT component, `bindings/wit`: built, asked every vector and called
# from a language that is not Rust.
#
# usage: wit.sh [<step>...]
#   vectors example, in the order given; both, where none is named. Neither
#   needs the other, so each runs whatever the other said (steps.sh).
#   vectors   composes the component with the one that answers every vector
#             through it, and runs the two under wasmtime (wasmtime.sh runs
#             it with the Spin adapters' suites). It needs node, wac and
#             wasmtime.
#   example   builds the component for release, and runs
#             bindings/wit/examples/python over it, in an environment of its
#             own under target/. It needs Python 3.10 or later.
#
# It needs the wasm32-wasip2 target. The component `example` builds is
# target/wasm32-wasip2/release/lunarlight_wit_component.wasm.
set -euo pipefail

cd "$(dirname "$0")/../.."
# shellcheck source=steps.sh
. .github/scripts/steps.sh

vectors() {
  cargo nextest run --locked --no-fail-fast -p lunarlight-wit --run-ignored only
}

example() {
  local python=target/wit-python example=bindings/wit/examples/python
  cargo build --locked --release -p lunarlight-wit-component --target wasm32-wasip2
  python3 -m venv "$python"
  "$python/bin/pip" install --quiet --disable-pip-version-check --require-hashes --only-binary :all: \
    --requirement "$example/requirements.txt"
  "$python/bin/python" "$example/redact.py" target/wasm32-wasip2/release/lunarlight_wit_component.wasm
}

steps=("$@")
[[ "$#" -gt 0 ]] || steps=(vectors example)
for step in "${steps[@]}"; do
  case "$step" in
    vectors) try vectors vectors ;;
    example) try example example ;;
    *)
      echo "wit: ${step} is no step; name vectors or example" >&2
      exit 2
      ;;
  esac
done
tried wit
