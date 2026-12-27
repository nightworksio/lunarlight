#!/usr/bin/env bash
# A wheel of lunarlight-native, the Python extension, for one Rust target,
# as python.yml and release.yml build each: by maturin, against the stable
# ABI of Python 3.11 the extension's pyo3 is built for, into
# bindings/python/dist. A Linux wheel is linked by zig against the oldest
# C library its tag names, glibc 2.17 for manylinux2014 or musl for
# musllinux_1_2, so the runner builds every Linux wheel, for either
# processor, with no image of that system; a wheel for macOS or Windows is
# linked by the runner's own linker.
#
# maturin and zig are installed by pip from .github/wheel-tools.txt, each
# pinned by its version and by the SHA-256 of every file pip may take, into
# the Python the job set up.
#
#   python-wheel.sh <rust target> [<compatibility>]
#
# <compatibility> is the tag a Linux wheel is built to, manylinux2014 or
# musllinux_1_2; a wheel for macOS or Windows takes none.
set -euo pipefail

cd "$(dirname "$0")/../.."

target="${1:?usage: python-wheel.sh <rust target> [<compatibility>]}"
compatibility="${2:-}"

python -m pip install --disable-pip-version-check --require-hashes --only-binary :all: \
  --requirement .github/wheel-tools.txt
# Added to the toolchain rust-toolchain.toml pins, which rustup reads here.
rustup target add "$target"

# maturin packs the licences and the notices it finds beside the manifest,
# which the repository holds at its root alone, and those of the crates in
# this wheel are written for it.
carried=(bindings/python/LICENSE-APACHE bindings/python/LICENSE-MIT bindings/python/NOTICE.md
  bindings/python/NOTICE-THIRD-PARTY.txt)
trap 'rm -f "${carried[@]}"' EXIT
python .github/scripts/licences.py put bindings/python
.github/scripts/install-tool.sh cargo-about
python .github/scripts/third_party.py bindings/python/Cargo.toml "$target" > bindings/python/NOTICE-THIRD-PARTY.txt

build=(build --manifest-path bindings/python/Cargo.toml --release --locked
  --target "$target" --out bindings/python/dist)
if [[ -n "$compatibility" ]]; then
  build+=(--zig --compatibility "$compatibility")
fi
python -m maturin "${build[@]}"
python .github/scripts/licences.py check bindings/python/dist/*.whl
