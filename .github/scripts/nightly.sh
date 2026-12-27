#!/usr/bin/env bash
# The nightly toolchain Miri and the fuzz targets build on, which
# .github/tools.json pins by its day. The nightly of the day would be another
# compiler on each run, and one that is broken would fail a change, or a
# night, that has nothing to do with it. pins.py says when the day pinned is
# old, and a pull request that moves it runs Miri and builds every fuzz
# target on the new one (fuzz.yml).
#
#   nightly.sh                             the toolchain, `nightly-<day>`
#   nightly.sh --at <commit>               the one the commit pins, or nothing
#   nightly.sh --install [<component>...]  install it, with each component
#
# It needs jq, and rustup to install.
set -euo pipefail

manifest="$(dirname "${BASH_SOURCE[0]}")/../tools.json"

# The toolchain of the manifest on stdin, or nothing where it pins none.
pinned() {
  jq -r '.toolchains.nightly.version // empty'
}

case "${1:-}" in
  --at)
    held="$(git show "${2:?usage: nightly.sh --at <commit>}:.github/tools.json")"
    pinned <<<"$held"
    exit
    ;;
  "" | --install) ;;
  *)
    echo "usage: nightly.sh [--at <commit> | --install [<component>...]]" >&2
    exit 2
    ;;
esac

toolchain="$(pinned < "$manifest")"
if [[ ! "$toolchain" =~ ^nightly-[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]]; then
  echo "nightly: .github/tools.json pins '${toolchain}', which is no nightly of a day" >&2
  exit 1
fi
if [[ "${1:-}" != --install ]]; then
  echo "$toolchain"
  exit
fi
shift
components=()
for component in "$@"; do
  components+=(--component "$component")
done
rustup toolchain install "$toolchain" --profile minimal ${components[@]+"${components[@]}"}
