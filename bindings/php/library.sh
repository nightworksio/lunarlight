#!/usr/bin/env bash
# Builds ext-lunarlight against the PHP on the PATH and prints where the
# library is that PHP loads, and nothing else: what cargo writes goes to
# stderr. `vectors.sh` and the PHP packages' `run.sh` both load it.
#
# It is the guard build (README.md): the one library every test loads, so
# that a package's suite and its proof of the hand-off run against the same
# code, and a release is built without it. Where LUNARLIGHT_PHP_EXTENSION
# names a library already built, that one is printed and nothing is built,
# and a variant is the one beside it, where this script would have copied
# it: CI builds them once for every package's job.
#
# The extension is a workspace of its own, which builds against PHP 8.4 or
# later with php-config, and against libclang for the bindings ext-php-rs
# generates. On macOS the build script finds Xcode's libclang through
# DYLD_FALLBACK_LIBRARY_PATH, which this sets where it is not.
#
# With `--without <component>` it builds the guard build of every other
# component the extension carries, a variant without that one, and prints
# where a copy of it is, beside the library cargo writes, which the next
# build of the whole extension replaces. A package's guard run loads it to
# show that the package answers alone where its component is not built in.
# `--without <component>-<part>`, as `--without webhook-sign`, leaves out
# that part of a component alone, and the package does that part itself.
#
# usage: library.sh [--without <component>|<component>-<part>]
set -euo pipefail

without=""
if [[ "${1:-}" == --without ]]; then
  without="${2:?--without takes the component to leave out}"
fi

if [[ -n "${LUNARLIGHT_PHP_EXTENSION:-}" ]]; then
  built="$LUNARLIGHT_PHP_EXTENSION"
  if [[ -n "$without" ]]; then
    built="$(dirname "$built")/without-${without}/$(basename "$built")"
  fi
  if [[ ! -f "$built" ]]; then
    echo "php: LUNARLIGHT_PHP_EXTENSION names ${LUNARLIGHT_PHP_EXTENSION}, and ${built} does not exist" >&2
    exit 1
  fi
  echo "$built"
  exit 0
fi

here="$(cd "$(dirname "$0")" && pwd)"
if ! command -v php-config > /dev/null; then
  echo "php: php-config is not on the PATH; install PHP 8.4 or later with its development files" >&2
  exit 1
fi
if [[ "$(uname)" == Darwin && -z "${DYLD_FALLBACK_LIBRARY_PATH:-}" ]]; then
  DYLD_FALLBACK_LIBRARY_PATH="$(xcode-select -p)/Toolchains/XcodeDefault.xctoolchain/usr/lib"
  export DYLD_FALLBACK_LIBRARY_PATH
fi

features=(--features guard)
if [[ -n "$without" ]]; then
  # The components are what the layers' features turn on, and their parts
  # the features named after one of them, so the next component or part the
  # extension carries is left in without a list here.
  others="$(cargo metadata --locked --no-deps --format-version 1 --manifest-path "${here}/Cargo.toml" |
    python3 -c '
import json, sys
features = json.load(sys.stdin)["packages"][0]["features"]
layers = ["base", "values", "engines", "edges", "proof"]
carried = sorted({c for layer in layers for c in features.get(layer, [])})
parts = sorted(f for f in features if f not in carried and any(f.startswith(c + "-") for c in carried))
left = sys.argv[1]
if left not in carried and left not in parts:
    sys.exit("php: the extension carries no component or part " + left + "; it carries " + " ".join(carried + parts))
kept = [c for c in carried if c != left] + [p for p in parts if p != left and not p.startswith(left + "-")]
print(",".join(["guard"] + kept))
' "$without")"
  features=(--no-default-features --features "$others")
fi
cargo build --locked --manifest-path "${here}/Cargo.toml" "${features[@]}" >&2
target="${CARGO_TARGET_DIR:-${here}/target}"
[[ "$target" == /* ]] || target="${PWD}/${target}"
library="${target}/debug/liblunarlight.so"
[[ -f "$library" ]] || library="${target}/debug/liblunarlight.dylib"
if [[ ! -f "$library" ]]; then
  echo "php: cargo built no liblunarlight under ${target}/debug" >&2
  exit 1
fi
if [[ -n "$without" ]]; then
  copy="${target}/debug/without-${without}"
  mkdir -p "$copy"
  cp "$library" "${copy}/"
  library="${copy}/$(basename "$library")"
fi
echo "$library"
