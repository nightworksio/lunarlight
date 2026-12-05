#!/usr/bin/env bash
# Checks that the wasm-bindgen on the PATH is the version in Cargo.lock: the
# command writes glue for the library of one version and no other.
#
# usage: wasm-bindgen.sh [--install]
#   --install   build the wasm-bindgen of the right version where it is not
#               the one on the PATH, rather than fail and say so
set -euo pipefail

cd "$(dirname "$0")/../.."

wanted="$(awk '$0 == "name = \"wasm-bindgen\"" { getline; gsub(/[^0-9.]/, ""); print; exit }' Cargo.lock)"
if [[ -z "$wanted" ]]; then
  echo "wasm-bindgen: Cargo.lock names no wasm-bindgen, so no version of its command is right" >&2
  exit 1
fi
found="$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }' || true)"
if [[ "$found" == "$wanted" ]]; then
  exit 0
fi
if [[ "${1:-}" != "--install" ]]; then
  echo "wasm-bindgen: Cargo.lock is on wasm-bindgen ${wanted} and the command on the PATH is ${found:-missing}; run \`cargo install --locked wasm-bindgen-cli --version ${wanted}\`, or pass --install" >&2
  exit 1
fi
cargo install --locked wasm-bindgen-cli --version "$wanted"
