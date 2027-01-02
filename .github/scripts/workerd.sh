#!/usr/bin/env bash
# Runs the tests that need workerd, the runtime of Cloudflare Workers. Each
# crate .cargo/mutants-wasm.toml lists for it builds its suite into a Worker
# and runs it under Miniflare, in a test that is ignored unless it is asked
# for.
#
# It needs node, the wasm32-unknown-unknown target, and a wasm-bindgen of
# the version in Cargo.lock, which wasm-bindgen.sh checks. miniflare.sh says
# where Miniflare comes from. lunarlight-moth-fetch's module is for every
# runtime of Fetch, and its tests run its sockets in Deno and in Bun too, so it
# needs both.
#
# usage: workerd.sh [--install] [nextest arguments]
#   --install   build the wasm-bindgen of the right version where it is not
#               the one on the PATH, and install a Deno or a Bun that is
#               missing, rather than fail and say so
set -euo pipefail

cd "$(dirname "$0")/../.."

install=()
if [[ "${1:-}" == "--install" ]]; then
  install=(--install)
  shift
  for tool in deno bun; do
    command -v "$tool" >/dev/null || .github/scripts/install-tool.sh "$tool"
  done
fi

.github/scripts/wasm-bindgen.sh ${install[@]+"${install[@]}"}

LUNARLIGHT_MINIFLARE="$(.github/scripts/miniflare.sh)"
export LUNARLIGHT_MINIFLARE

# The mutants of WebCrypto's glue, and of the bindings of R2, D1 and a
# Durable Object, are tested in Node, and each is run in a Worker too.
crates="$(python3 .github/scripts/mutants-wasm.py tested workerd)"
packages=(-p lunarlight-crypto-webcrypto -p lunarlight-files-r2 -p lunarlight-store-d1)
packages+=(-p lunarlight-store-durable-object)
while IFS= read -r crate; do
  packages+=(-p "$crate")
done <<<"$crates"
cargo nextest run --locked --no-fail-fast "${packages[@]}" --run-ignored only "$@"
