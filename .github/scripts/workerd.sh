#!/usr/bin/env bash
# Runs the tests that need workerd, the runtime of Cloudflare Workers. Each
# crate .cargo/mutants-wasm.toml lists for it builds its suite into a Worker
# and runs it under Miniflare, in a test that is ignored unless it is asked
# for.
#
# It needs node, the wasm32-unknown-unknown target, and a wasm-bindgen of
# the version in Cargo.lock, which wasm-bindgen.sh checks. miniflare.sh says
# where Miniflare comes from.
#
# usage: workerd.sh [--install] [nextest arguments]
#   --install   build the wasm-bindgen of the right version where it is not
#               the one on the PATH, rather than fail and say so
set -euo pipefail

cd "$(dirname "$0")/../.."

install=()
if [[ "${1:-}" == "--install" ]]; then
  install=(--install)
  shift
fi

.github/scripts/wasm-bindgen.sh ${install[@]+"${install[@]}"}

LUNARLIGHT_MINIFLARE="$(.github/scripts/miniflare.sh)"
export LUNARLIGHT_MINIFLARE

# The mutants of WebCrypto's glue are tested in Node, and it is run in a
# Worker too.
crates="$(python3 .github/scripts/mutants-wasm.py tested workerd)"
packages=(-p lunarlight-crypto-webcrypto)
while IFS= read -r crate; do
  packages+=(-p "$crate")
done <<<"$crates"
cargo nextest run --locked "${packages[@]}" --run-ignored only "$@"
