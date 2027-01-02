#!/usr/bin/env bash
# A run of the workspace's tests that goes on past a crate whose tests do
# not build:
#
#   unbuilt.sh cargo nextest run <--workspace | -p <crate>...> --all-features [<argument>...]
#
# Neither cargo test nor nextest runs one test where one crate's do not
# build: `--no-fail-fast` is of tests that fail, and `--keep-going` is a flag
# of cargo build, which neither takes. So where the command ends by a build
# that failed, and only there, the tests are built once more past every crate
# that does not, each error said, and the command is asked again for the
# crates whose tests all built, which unbuilt.py tells. The run ends as the
# first did all the same. Where the build passes, this is the command and
# nothing else.
set -euo pipefail

# What nextest ends by where cargo could not build the tests.
unbuilt=101
here="$(cd "$(dirname "$0")" && pwd)"

ended=0
"$@" || ended=$?
if [[ "$ended" -ne "$unbuilt" ]]; then
  exit "$ended"
fi

# The crates the command names, where it names any, and the rest of it.
named=()
rest=()
while [[ "$#" -gt 0 ]]; do
  case "$1" in
    -p)
      named+=("$2")
      shift 2
      ;;
    --workspace) shift ;;
    *)
      rest+=("$1")
      shift
      ;;
  esac
done
scope=(--workspace)
if [[ "${#named[@]}" -gt 0 ]]; then
  scope=()
  for crate in "${named[@]}"; do
    scope+=(-p "$crate")
  done
fi

echo "unbuilt: the tests do not all build, so each crate's are built past those that fail"
told="$(mktemp)"
trap 'rm -f "$told"' EXIT
cargo metadata --locked --no-deps --format-version 1 > "$told" || exit "$ended"
cargo build "${scope[@]}" --all-features --locked --bins --tests --examples --keep-going \
  --message-format=json-render-diagnostics >> "$told" || true

ready=()
missing=()
while read -r outcome crate; do
  if [[ "${#named[@]}" -gt 0 && " ${named[*]} " != *" ${crate} "* ]]; then
    continue
  fi
  if [[ "$outcome" == built ]]; then ready+=(-p "$crate"); else missing+=("$crate"); fi
done < <(python3 "${here}/unbuilt.py" < "$told")
if [[ "${#ready[@]}" -gt 0 && "${#missing[@]}" -gt 0 ]]; then
  "${rest[@]}" "${ready[@]}" || true
fi
if [[ "${#missing[@]}" -gt 0 ]]; then
  echo "::error::the tests of these do not build, and none of theirs ran: ${missing[*]}"
fi
exit "$ended"
