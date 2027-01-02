#!/usr/bin/env bash
# Builds every core crate and backend for both wasm32 targets (SPEC 2.1,
# principle 2), and each one that has a `js` feature once more with it, the
# `lunarlight` crate with its layers, by default and with `js`, and
# lunarlight-crypto-native's `Ring` for wasm32-wasip1 and wasm32-wasip2.
# The list is asked of lunarlight-arch, whose table is the one place that says
# which crates are core crates or backends and which are runtime adapters.
#
# No build needs the one before it, so each is made past every crate that
# fails and whatever another said; the run ends red with a list of those that
# failed (steps.sh).
set -euo pipefail

cd "$(dirname "$0")/../.."
# shellcheck source=steps.sh
. .github/scripts/steps.sh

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
  RUSTFLAGS="-D warnings" cargo build --locked --keep-going "$@"
}

for target in wasm32-unknown-unknown wasm32-wasip2; do
  echo "wasm: ${target}"
  try "the core crates on ${target}" build --target "$target" "${packages[@]}"
done

# The `lunarlight` crate is no core crate, since its adapters reach a
# runtime, but it builds for both targets with the features of its layers,
# which are core crates and backends alone, and by default, which leaves out there the
# adapters no wasm32 target has (ADR-0011).
for target in wasm32-unknown-unknown wasm32-wasip2; do
  echo "wasm: ${target}, the lunarlight crate by its layers and by default"
  try "the lunarlight crate by its layers on ${target}" build --target "$target" -p lunarlight \
    --no-default-features --features base,values,engines,edges,proof
  try "the lunarlight crate on ${target}" build --target "$target" -p lunarlight
done

# lunarlight-crypto-native is an adapter, not a core crate, since AWS-LC
# builds for no wasm32 target and its feature takes nothing there, but its
# `Ring` builds for both of WASI's, by default and with every feature:
# ring compiles C of its own with no sysroot, so what it needs is a clang
# that has the WebAssembly target and the llvm-ar beside it. Ubuntu's
# clang has it and Apple's has not, so the first clang that compiles for
# the target is taken, Homebrew's LLVM after the one on the path, and
# cargo is told it for the target alone. The toolchain file installs
# wasm32-wasip2, and wasm32-wasip1 is added here; adding one that is
# installed does nothing. clippy's lints are held here too, since no
# other gate checks the crate for a wasm32 target.
ringed() {
  local target="$1" under="${1//-/_}" wasi_cc="" wasi_ar cc
  shift
  for cc in clang "$(brew --prefix llvm 2>/dev/null || true)/bin/clang"; do
    if command -v "$cc" >/dev/null &&
      echo 'int f(void) { return 0; }' |
      "$cc" --target=wasm32-wasip1 -nostdlibinc -x c -c -o /dev/null - 2>/dev/null; then
      wasi_cc="$(command -v "$cc")"
      break
    fi
  done
  if [[ -z "$wasi_cc" ]]; then
    echo "wasm: no clang compiles for wasm32, which ring needs for WASI" >&2
    return 1
  fi
  wasi_ar="$(dirname "$(realpath "$wasi_cc")")/llvm-ar"
  if [[ ! -x "$wasi_ar" ]]; then
    echo "wasm: ${wasi_cc} has no llvm-ar beside it, at ${wasi_ar}" >&2
    return 1
  fi
  echo "wasm: ${target}, lunarlight-crypto-native with ring, by ${wasi_cc}"
  rustup target add "$target"
  export "CC_${under}=${wasi_cc}" "AR_${under}=${wasi_ar}"
  "$@" --target "$target" -p lunarlight-crypto-native
}
for target in wasm32-wasip1 wasm32-wasip2; do
  try "clippy of lunarlight-crypto-native with ring on ${target}" ringed "$target" \
    env RUSTFLAGS="-D warnings" cargo clippy --locked --keep-going --all-features
  try "lunarlight-crypto-native with ring on ${target}" ringed "$target" build
done
# On wasm32-unknown-unknown neither library is built and the crate carries
# neither implementation, which is held to build without a warning too.
echo "wasm: wasm32-unknown-unknown, lunarlight-crypto-native with neither library"
try "clippy of lunarlight-crypto-native with neither library" \
  env RUSTFLAGS="-D warnings" cargo clippy --locked --keep-going --target wasm32-unknown-unknown \
  -p lunarlight-crypto-native --all-features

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
  try "the core crates with js" build --target wasm32-unknown-unknown "${js[@]}"
fi
echo "wasm: wasm32-unknown-unknown, the lunarlight crate with js"
try "the lunarlight crate with js" build --target wasm32-unknown-unknown -p lunarlight --features js
tried wasm
