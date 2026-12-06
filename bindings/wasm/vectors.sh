#!/usr/bin/env bash
# Builds the module once per engine, as a Worker that uses one engine would
# carry it, runs that engine's vectors through it, and holds each build to
# its size budget. Then the build of redact and webhook together, which SPEC
# 2.3 gives a budget of its own.
#
# It needs node, the wasm32-unknown-unknown target, and the wasm-bindgen of
# the version in Cargo.lock: the command writes glue for the library of one
# version and no other. `--workerd` runs the vectors inside workerd too,
# through Miniflare, as .github/scripts/miniflare.sh provides it.
#
# usage: vectors.sh [--workerd]
set -euo pipefail

cd "$(dirname "$0")/../.."

# In bytes, gzipped. A budget is raised on purpose, in the change that needs
# it. Each is the size of the build with some room above it. Most of redact
# is the regex compiler its callers' patterns need, and Aho-Corasick.
budget() {
  case "$1" in
    redact) echo 245000 ;;
    webhook) echo 195000 ;;
    statement) echo 165000 ;;
    # SPEC 2.3: what a Worker that redacts and verifies carries.
    redact,webhook) echo 400000 ;;
    *) return 1 ;;
  esac
}

wanted="$(awk '$0 == "name = \"wasm-bindgen\"" { getline; gsub(/[^0-9.]/, ""); print; exit }' Cargo.lock)"
found="$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }' || true)"
if [[ "$found" != "$wanted" ]]; then
  echo "wasm: Cargo.lock is on wasm-bindgen ${wanted} and the command on the PATH is ${found:-missing}; run \`cargo install --locked wasm-bindgen-cli --version ${wanted}\`" >&2
  exit 1
fi

target="${CARGO_TARGET_DIR:-target}"
out="${target}/wasm-bindgen"
workerd=()
if [[ "${1:-}" == "--workerd" ]]; then
  workerd=(--workerd "$(.github/scripts/miniflare.sh)")
fi

# Small rather than fast: the module is what a Worker uploads, and the
# engines spend their time in loops that the size settings leave alone.
# Nothing is stripped here: wasm-bindgen reads the Wasm features the module
# uses from a section that stripping removes, and it leaves out the names
# itself.
export CARGO_PROFILE_RELEASE_OPT_LEVEL=z
export CARGO_PROFILE_RELEASE_LTO=true
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_DEBUG=false
export CARGO_PROFILE_RELEASE_STRIP=false

failed=0
for features in redact webhook statement redact,webhook; do
  name="${features//,/-}"
  cargo build --locked --release --target wasm32-unknown-unknown -p lunarlight-wasm \
    --no-default-features --features "$features"
  rm -rf "${out:?}/${name}"
  wasm-bindgen --target web --remove-name-section --remove-producers-section \
    --out-dir "${out}/${name}" --out-name engines \
    "${target}/wasm32-unknown-unknown/release/lunarlight_wasm.wasm"
  size="$(gzip -9 -c "${out}/${name}/engines_bg.wasm" | wc -c | tr -d ' ')"
  most="$(budget "$features")"
  echo "wasm ${features}: ${size} bytes gzipped, of ${most}"
  if [[ "$size" -gt "$most" ]]; then
    failed=1
  fi
  if [[ "$features" != *,* ]]; then
    node packages/ts/tools/wasm.ts "$features" "${out}/${name}" ${workerd[@]+"${workerd[@]}"} || failed=1
  fi
done
exit "$failed"
