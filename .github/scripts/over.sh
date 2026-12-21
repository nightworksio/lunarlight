#!/usr/bin/env bash
# A cargo command over the crates of PACKAGES, space separated, in place of
# the whole workspace: each `--workspace` among its arguments is left out
# for a `-p` of every crate. With no PACKAGES it runs as it is written, as on
# a push to main. CI names there what a pull request reaches (affected.py).
#
#   over.sh <command> [<argument>...]
#   over.sh --if <crate> <command> [<argument>...]    where <crate> is one
set -euo pipefail

read -r -a crates <<<"${PACKAGES:-}"

if [[ "${1:-}" == --if ]]; then
  wanted="${2:?usage: over.sh --if <crate> <command> [<argument>...]}"
  shift 2
  if [[ "${#crates[@]}" -gt 0 && " ${crates[*]} " != *" ${wanted} "* ]]; then
    echo "over: the change does not reach ${wanted}"
    exit 0
  fi
fi
[[ "$#" -gt 0 ]] || { echo "usage: over.sh [--if <crate>] <command> [<argument>...]" >&2; exit 2; }

command=()
for argument in "$@"; do
  if [[ "$argument" == --workspace && "${#crates[@]}" -gt 0 ]]; then
    for crate in "${crates[@]}"; do
      command+=(-p "$crate")
    done
  else
    command+=("$argument")
  fi
done
exec "${command[@]}"
