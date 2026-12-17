#!/usr/bin/env bash
# Checks that the wasm-bindgen on the PATH, and its wasm-bindgen-test-runner,
# are the version in Cargo.lock: the command writes glue for the library of
# one version and no other.
#
# usage: wasm-bindgen.sh [--install]
#   --install   install the right version where it is not the one on the
#               PATH, rather than fail and say so: the release's own build,
#               pinned in .github/tools.json by its SHA-256 (install-tool.sh),
#               which a shard installs in seconds; or, where the pin is of
#               another version or has no build for the system, the one cargo
#               builds from source
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
cd "${here}/../.."

wanted="$(awk '$0 == "name = \"wasm-bindgen\"" { getline; gsub(/[^0-9.]/, ""); print; exit }' Cargo.lock)"
if [[ -z "$wanted" ]]; then
  echo "wasm-bindgen: Cargo.lock names no wasm-bindgen, so no version of its command is right" >&2
  exit 1
fi
found="$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }' || true)"
runner="$(wasm-bindgen-test-runner --version 2>/dev/null | awk '{ print $2 }' || true)"
if [[ "$found" == "$wanted" && "$runner" == "$wanted" ]]; then
  exit 0
fi
if [[ "${1:-}" != "--install" ]]; then
  echo "wasm-bindgen: Cargo.lock is on wasm-bindgen ${wanted} and the command on the PATH is ${found:-missing}, its test runner ${runner:-missing}; run \`cargo install --locked wasm-bindgen-cli --version ${wanted}\`, or pass --install" >&2
  exit 1
fi
if [[ "$("${here}/install-tool.sh" --version wasm-bindgen 2>/dev/null || true)" == "$wanted" ]] \
  && "${here}/install-tool.sh" wasm-bindgen && "${here}/install-tool.sh" wasm-bindgen-test-runner; then
  exit 0
fi
cargo install --locked wasm-bindgen-cli --version "$wanted"
