#!/usr/bin/env bash
# Runs the tests of every Python package with the library cargo built, as
# tests/suite.rs hands it in LUNARLIGHT_PYTHON_EXTENSION, or with one this
# builds where none is handed: the vectors of each component the extension
# carries, and that nothing prints a secret. The library is laid out with
# the extension's Python glue as the module `lunarlight_native`, in a
# directory of its own that PYTHONPATH puts before the packages'
# environment, so the tests import it and no wheel. The packages are synced
# from their lockfile as python.sh's vectors step syncs them, but for the
# extension, which uv neither builds nor installs here.
#
# It needs uv, and a Python the packages' lockfile serves.
#
# usage: vectors.sh
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "${here}/../.." && pwd)"

library="${LUNARLIGHT_PYTHON_EXTENSION:-}"
if [[ -z "$library" ]]; then
  (cd "$here" && cargo build --locked >&2)
  target="${CARGO_TARGET_DIR:-${here}/target}"
  library="${target}/debug/liblunarlight_python.so"
  [[ -f "$library" ]] || library="${target}/debug/liblunarlight_python.dylib"
fi
if [[ ! -f "$library" ]]; then
  echo "python: there is no library at ${library}" >&2
  exit 1
fi

laid="$(mktemp -d)"
trap 'rm -rf "$laid"' EXIT
cp -R "${here}/python/lunarlight_native" "${laid}/lunarlight_native"
# The name maturin gives the module under the stable ABI, which Python
# finds on every system it builds for.
cp "$library" "${laid}/lunarlight_native/_native.abi3.so"

# The kit's own packages, by the names uv knows them by, which it builds
# from source: each member, as python.sh names them.
own=()
while IFS= read -r package; do
  own+=(--no-binary-package "$(awk -F'"' '/^name = /{ print $2; exit }' "${root}/packages/python/${package}/pyproject.toml")")
done < <("${root}/.github/scripts/python.sh" list)

cd "${root}/packages/python"
uv sync --all-packages --locked --no-build "${own[@]}" --no-install-package lunarlight-native
PYTHONPATH="$laid" uv run --no-sync pytest -p no:cacheprovider
