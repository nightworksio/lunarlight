#!/usr/bin/env bash
# Builds the module with the engines named, as a Worker that uses them would
# carry it, and writes it with its glue to
# ${CARGO_TARGET_DIR:-target}/wasm-bindgen/<engines joined by ->. It prints
# where, and vectors.sh holds what it built to its budget.
#
# It needs the wasm32-unknown-unknown target, the wasm-bindgen of the
# version in Cargo.lock (the command writes glue for the library of one
# version and no other), and the wasm-opt of the binaryen named below,
# which .github/scripts/install-tool.sh installs in CI.
#
# usage: build.sh <engine>[,<engine>…]
set -euo pipefail

cd "$(dirname "$0")/../.."

features="${1:?usage: build.sh <engine>[,<engine>…]}"

wanted="$(awk '$0 == "name = \"wasm-bindgen\"" { getline; gsub(/[^0-9.]/, ""); print; exit }' Cargo.lock)"
found="$(wasm-bindgen --version 2>/dev/null | awk '{ print $2 }' || true)"
if [[ "$found" != "$wanted" ]]; then
  echo "wasm: Cargo.lock is on wasm-bindgen ${wanted} and the command on the PATH is ${found:-missing}; run \`cargo install --locked wasm-bindgen-cli --version ${wanted}\`" >&2
  exit 1
fi

# The binaryen whose wasm-opt shrinks the module. Another version shrinks it
# otherwise, and the budgets are measured with this one.
BINARYEN=134
optimizer="$(wasm-opt --version 2>/dev/null | awk '{ print $3 }' || true)"
if [[ "$optimizer" != "$BINARYEN" ]]; then
  echo "wasm: the module is shrunk by the wasm-opt of binaryen ${BINARYEN}, and the command on the PATH is ${optimizer:-missing}; install binaryen ${BINARYEN}" >&2
  exit 1
fi

target="${CARGO_TARGET_DIR:-target}"
out="${target}/wasm-bindgen/${features//,/-}"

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

# A path a panic names is said from a neutral root, so the module names
# neither the machine nor whoever built it: the crates cargo fetched, the
# toolchain's own sources, and this checkout.
cargo_home="${CARGO_HOME:-${HOME}/.cargo}"
sysroot="$(rustc --print sysroot)"
CARGO_ENCODED_RUSTFLAGS="$(printf '%s\x1f' \
  "--remap-path-prefix=${cargo_home}=/cargo" \
  "--remap-path-prefix=${sysroot}=/rust" \
  "--remap-path-prefix=$(pwd)=/lunarlight")"
export CARGO_ENCODED_RUSTFLAGS="${CARGO_ENCODED_RUSTFLAGS%$'\x1f'}"

cargo build --locked --release --target wasm32-unknown-unknown -p lunarlight-wasm \
  --no-default-features --features "$features" >&2
rm -rf "${out:?}"
wasm-bindgen --target web --remove-name-section --remove-producers-section \
  --out-dir "$out" --out-name engines \
  "${target}/wasm32-unknown-unknown/release/lunarlight_wasm.wasm"
# What a Worker uploads is gzipped, so the passes are the ones that make the
# gzipped module smallest: -Oz and -Os make it smaller raw and larger
# gzipped, since what they leave compresses worse. The Wasm features enabled
# are the ones rustc builds for wasm32-unknown-unknown with, so wasm-opt
# neither refuses the module nor reaches for one a host may lack.
wasm-opt -O1 --duplicate-function-elimination --remove-unused-module-elements \
  --enable-bulk-memory --enable-multivalue --enable-mutable-globals \
  --enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext \
  "${out}/engines_bg.wasm" -o "${out}/engines_bg.wasm"
echo "$out"
