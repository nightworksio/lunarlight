#!/usr/bin/env bash
# Builds every core crate for both wasm32 targets (SPEC 2.1, principle 2),
# and each one that has a `js` feature once more with it, and the
# `lunarlight` crate with its layers, by default and with `js`.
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

# Every build is refused on a warning. The calls of lunarlight-arch are not
# builds for a target, so they are left with the flags of the host.
build() {
  RUSTFLAGS="-D warnings" cargo build --locked "$@"
}

for target in wasm32-unknown-unknown wasm32-wasip2; do
  echo "wasm: ${target}"
  build --target "$target" "${packages[@]}"
done

# The `lunarlight` crate is no core crate, since its adapters reach a
# runtime, but it builds for both targets with the features of its layers,
# which are core crates alone, and by default, which leaves out there the
# adapters no wasm32 target has (ADR-0011).
for target in wasm32-unknown-unknown wasm32-wasip2; do
  echo "wasm: ${target}, the lunarlight crate by its layers and by default"
  build --target "$target" -p lunarlight \
    --no-default-features --features base,values,engines,edges,proof
  build --target "$target" -p lunarlight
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
  build --target wasm32-unknown-unknown "${js[@]}"
fi
echo "wasm: wasm32-unknown-unknown, the lunarlight crate with js"
build --target wasm32-unknown-unknown -p lunarlight --features js
