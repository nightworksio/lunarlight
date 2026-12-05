#!/usr/bin/env bash
# Runs the tests that need workerd, the runtime of Cloudflare Workers. Each
# crate below builds its suite into a Worker and runs it under Miniflare,
# in a test that is ignored unless it is asked for.
#
# It needs node, the wasm32-unknown-unknown target, and a wasm-bindgen of
# the version in Cargo.lock: the command writes glue for the library of one
# version and no other. Miniflare is installed into target/workerd from
# the lockfile in .github/workerd, unless LUNARLIGHT_MINIFLARE names a
# directory it is in.
#
# usage: workerd.sh [--install] [nextest arguments]
#   --install   build the wasm-bindgen of the right version where it is not
#               the one on the PATH, rather than fail and say so
set -euo pipefail

# A crate is added by adding its name.
crates=(
  lunarlight-egress-fetch
  lunarlight-store-d1
  lunarlight-store-durable-object
)

cd "$(dirname "$0")/../.."

install=0
if [[ "${1:-}" == "--install" ]]; then
  install=1
  shift
fi

wanted="$(awk '$0 == "name = \"wasm-bindgen\"" { getline; gsub(/[^0-9.]/, ""); print; exit }' Cargo.lock)"
if [[ -z "$wanted" ]]; then
  echo "workerd: Cargo.lock names no wasm-bindgen, so no version of its command is right" >&2
  exit 1
fi
found="$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }' || true)"
if [[ "$found" != "$wanted" ]]; then
  if [[ "$install" -eq 0 ]]; then
    echo "workerd: Cargo.lock is on wasm-bindgen ${wanted} and the command on the PATH is ${found:-missing}; run \`cargo install --locked wasm-bindgen-cli --version ${wanted}\`, or pass --install" >&2
    exit 1
  fi
  cargo install --locked wasm-bindgen-cli --version "$wanted"
fi

if [[ -z "${LUNARLIGHT_MINIFLARE:-}" ]]; then
  # `npm ci` installs what the lockfile names and nothing else, and runs no
  # package's install script. It installs under target/, which every check
  # that walks the tree leaves out.
  LUNARLIGHT_MINIFLARE="${PWD}/target/workerd"
  mkdir -p "$LUNARLIGHT_MINIFLARE"
  cp .github/workerd/package.json .github/workerd/package-lock.json "$LUNARLIGHT_MINIFLARE/"
  npm ci --ignore-scripts --no-audit --no-fund --prefix "$LUNARLIGHT_MINIFLARE"
fi
export LUNARLIGHT_MINIFLARE

packages=()
for crate in "${crates[@]}"; do
  packages+=(-p "$crate")
done
cargo nextest run --locked "${packages[@]}" --run-ignored only "$@"
