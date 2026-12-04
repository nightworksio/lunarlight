#!/usr/bin/env bash
# Builds every core crate for both wasm32 targets (SPEC 2.1, principle 2),
# and each one that has a `js` feature once more with it.
# The list of core crates is asked of lunarlight-arch, whose table is the one
# place that says which crates are core and which are runtime adapters.
set -euo pipefail

cd "$(dirname "$0")/../.."

packages=()
while IFS= read -r name; do
  packages+=(-p "$name")
done < <(cargo run --quiet --locked -p lunarlight-arch -- core)

if [[ "${#packages[@]}" -eq 0 ]]; then
  echo "wasm: lunarlight-arch named no core crate, so nothing would be built" >&2
  exit 1
fi

for target in wasm32-unknown-unknown wasm32-wasip2; do
  echo "wasm: ${target}"
  RUSTFLAGS="-D warnings" cargo build --locked --target "$target" "${packages[@]}"
done

# A `js` feature is what a core crate is on wasm32-unknown-unknown beside a
# JavaScript host, and no default build compiles it. Each core crate whose
# manifest declares one is built once more with it on. The list is asked of
# lunarlight-arch too, which reads it from the manifests, so the next crate
# to grow the feature is built with it and nothing here changes.
js=()
while IFS= read -r name; do
  js+=(-p "$name" --features "${name}/js")
done < <(cargo run --quiet --locked -p lunarlight-arch -- js)

if [[ "${#js[@]}" -eq 0 ]]; then
  echo "wasm: no core crate declares a js feature"
else
  echo "wasm: wasm32-unknown-unknown with js: ${js[*]}"
  RUSTFLAGS="-D warnings" cargo build --locked --target wasm32-unknown-unknown "${js[@]}"
fi
