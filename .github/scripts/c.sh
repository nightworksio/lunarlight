#!/usr/bin/env bash
# The gates of the C ABI, `bindings/c`, that the workspace's own do not
# run (SPEC 2.3). Its tests and its vectors run with the workspace's.
#
# usage: c.sh [header|native|wasm|miri|apple|linux]...
#   header  writes bindings/c/lunarlight.h again with the cbindgen
#           .github/tools.json pins, and fails where it differs from the
#           header that is committed. `c.sh write` writes it and stops.
#   native  builds the crate as a shared and as a static library.
#   wasm    builds it as a module for wasm32-unknown-unknown, and fails
#           where the module imports anything: a runtime with no host
#           functions of its own runs it.
#   miri    runs the crate's tests under Miri, on the nightly nightly.sh
#           pins, which finds undefined behaviour in what its unsafe
#           blocks read and free, and fails where a test leaks: a `_free`
#           that gave nothing back is told apart from one that did.
#   apple   builds it as a static library for each of Apple's platforms, in
#           target/apple/<platform>, which swift.sh packs. It needs a Mac.
#   linux   builds it as a static library for Linux on x86_64 and aarch64,
#           in target/linux/<target>, which swift.sh packs too.
#   Without a step, every one but `write`, `apple` and `linux`.
#
# No step needs the one before it, so each runs whatever another said, and
# the run ends red with a list of those that failed (steps.sh).
#
# `native`, `wasm`, `apple` and `linux` build every component, or those
# LUNARLIGHT_C_FEATURES names, the crate's features with commas between
# them, for a library that carries no more than its language or its
# application uses.
set -euo pipefail

cd "$(dirname "$0")/../.."
# shellcheck source=steps.sh
. .github/scripts/steps.sh

crate=bindings/c
header="${crate}/lunarlight.h"

# The header as the pinned cbindgen writes it, into the file named.
written() {
  local into="$1" pinned found
  pinned="$(.github/scripts/install-tool.sh --version cbindgen)"
  found="$(cbindgen --version 2>/dev/null | awk '{ print $2 }' || true)"
  if [[ "$found" != "$pinned" ]]; then
    echo "c: the header is written by cbindgen ${pinned}, and the command on the PATH is ${found:-missing}; install-tool.sh cbindgen installs it" >&2
    exit 1
  fi
  cbindgen --quiet --config "${crate}/cbindgen.toml" --crate lunarlight-c --output "$into" "$crate"
}

header() {
  local fresh
  fresh="$(mktemp)"
  written "$fresh"
  if ! diff -u "$header" "$fresh"; then
    rm -f "$fresh"
    echo "c: ${header} is not what cbindgen writes from the crate; write it again with .github/scripts/c.sh write" >&2
    exit 1
  fi
  rm -f "$fresh"
}

# The flags every library is built with, as cargo reads them: a warning
# fails the build, and a path a panic names is said from a neutral root, so
# a library names neither the machine nor whoever built it: the crates
# cargo fetched, the toolchain's own sources, and this checkout. The
# module Go embeds is one of them, and is released.
remapped() {
  local cargo_home sysroot flags
  cargo_home="${CARGO_HOME:-${HOME}/.cargo}"
  sysroot="$(rustc --print sysroot)"
  flags="$(printf '%s\x1f' \
    "-Dwarnings" \
    "--remap-path-prefix=${cargo_home}=/cargo" \
    "--remap-path-prefix=${sysroot}=/rust" \
    "--remap-path-prefix=$(pwd)=/lunarlight")"
  CARGO_ENCODED_RUSTFLAGS="${flags%$'\x1f'}"
  export CARGO_ENCODED_RUSTFLAGS
}

# Which components a library carries, as cargo is told it.
carrying() {
  if [[ -n "${LUNARLIGHT_C_FEATURES:-}" ]]; then
    printf '%s' "--no-default-features --features=${LUNARLIGHT_C_FEATURES}"
  fi
}

# The crate is an rlib for the workspace, so that no build of the workspace
# links a library it does not use; each library is asked for here.
native() {
  local features
  read -ra features <<<"$(carrying)"
  remapped
  cargo rustc --locked -p lunarlight-c --release ${features[@]+"${features[@]}"} --crate-type cdylib
  cargo rustc --locked -p lunarlight-c --release ${features[@]+"${features[@]}"} --crate-type staticlib
}

wasm() {
  local module=target/wasm32-unknown-unknown/release/lunarlight_c.wasm features
  read -ra features <<<"$(carrying)"
  remapped
  cargo rustc --locked -p lunarlight-c --release ${features[@]+"${features[@]}"} \
    --target wasm32-unknown-unknown --crate-type cdylib
  # The import section is section 2 of a module, and holds a count before
  # its imports; a module with none has no such section or a count of 0.
  python3 - "$module" <<'PY'
import sys

module = open(sys.argv[1], "rb").read()


def leb(at):
    value, shift = 0, 0
    while True:
        byte = module[at]
        at += 1
        value |= (byte & 0x7F) << shift
        shift += 7
        if byte < 0x80:
            return value, at


if module[:4] != b"\0asm":
    sys.exit(f"c: {sys.argv[1]} is not a WebAssembly module")
at = 8
while at < len(module):
    section = module[at]
    size, at = leb(at + 1)
    if section == 2 and leb(at)[0] > 0:
        sys.exit(f"c: {sys.argv[1]} imports {leb(at)[0]} functions or values, and imports nothing")
    at += size
print(f"c: {sys.argv[1]} imports nothing")
PY
}

# The oldest systems a library is built for, which the platforms of
# packages/swift/Package.swift name too (test_swift_engine.py). The archives
# are rustc's, which dates nothing in one, and lipo puts those of a platform
# side by side, so the same commit and toolchain write the same bytes.
apple() {
  local features platform triples triple
  read -ra features <<<"$(carrying)"
  remapped
  export MACOSX_DEPLOYMENT_TARGET=13.0 IPHONEOS_DEPLOYMENT_TARGET=16.0
  # Nothing in the loop reads the list it goes through.
  while read -r platform triples; do
    local archives=()
    for triple in $triples; do
      rustup target add "$triple" </dev/null
      cargo rustc --locked -p lunarlight-c --release ${features[@]+"${features[@]}"} \
        --target "$triple" --crate-type staticlib </dev/null
      archives+=("target/${triple}/release/liblunarlight_c.a")
    done
    mkdir -p "target/apple/${platform}"
    xcrun lipo -create "${archives[@]}" -output "target/apple/${platform}/liblunarlight_c.a"
  done <<'PLATFORMS'
ios aarch64-apple-ios
simulator aarch64-apple-ios-sim x86_64-apple-ios
macos aarch64-apple-darwin x86_64-apple-darwin
PLATFORMS
}

# Nothing is linked and no C is compiled, so one machine builds both. A
# static library names what it takes of glibc without a version, and an
# application's linker finds each in the glibc it is built on: which glibc is
# old enough is a matter of what is named, and swift.sh published links it
# with the oldest.
linux() {
  local features triple
  read -ra features <<<"$(carrying)"
  remapped
  for triple in x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu; do
    rustup target add "$triple"
    cargo rustc --locked -p lunarlight-c --release ${features[@]+"${features[@]}"} \
      --target "$triple" --crate-type staticlib
    mkdir -p "target/linux/${triple}"
    install -m 0644 "target/${triple}/release/liblunarlight_c.a" "target/linux/${triple}/liblunarlight_c.a"
  done
}

miri() {
  local toolchain
  toolchain="$(.github/scripts/nightly.sh)"
  .github/scripts/nightly.sh --install miri
  cargo "+${toolchain}" miri setup
  cargo "+${toolchain}" miri test --locked --no-fail-fast -p lunarlight-c --lib --test calls --test panic_hook --test freed
}

steps=("$@")
if [[ "${#steps[@]}" -eq 0 ]]; then
  steps=(header native wasm miri)
fi
for step in "${steps[@]}"; do
  case "$step" in
    write) try write written "$header" ;;
    header | native | wasm | miri | apple | linux)
      echo "c: ${step}"
      try "$step" "$step"
      ;;
    *)
      echo "c: there is no step ${step}; c.sh names them" >&2
      exit 2
      ;;
  esac
done
tried c
