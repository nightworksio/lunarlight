#!/usr/bin/env bash
# Runs a cargo-mutants command over the mutants the kit's mutants tier takes.
#
#   kit-mutants.sh <command> [<argument>...]
#
# Where MUTANTS_SELECTED names a file, the mutants it names and no other
# (a shard's own, which shards.py dealt of those kit-ledger.py plan took),
# by `--re` patterns that match each name whole and `--in-diff` of a diff
# that adds the lines they are on, and none at all where it names none;
# cargo-mutants 27 applies `--re` to every mutant but one that deletes a
# field of a struct expression, and the diff keeps those to the names'
# lines (kit-ledger.py lines). Otherwise those of the change kit-diff.sh
# reads from EVENT and BASE, by `--in-diff`, or every one where there is no
# change to read.
#
# The command runs under bounded.sh, so each test it starts is held to a
# bound of memory and a mutant that allocates without end fails its own
# test rather than take the runner.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
[[ "$#" -gt 0 ]] || { echo "usage: kit-mutants.sh <command> [<argument>...]" >&2; exit 2; }

if [[ -n "${MUTANTS_SELECTED:-}" ]]; then
  if ! grep -q '[^[:space:]]' "$MUTANTS_SELECTED"; then
    echo "kit-mutants: no mutant is taken" >&2
    exit 0
  fi
  patterns="$(python3 "${here}/kit-ledger.py" regexes "$MUTANTS_SELECTED")"
  scope=()
  while IFS= read -r pattern; do
    scope+=(--re "$pattern")
  done <<<"$patterns"
  lines="$(mktemp "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/kit-lines.XXXXXX")"
  python3 "${here}/kit-ledger.py" lines "$MUTANTS_SELECTED" > "$lines"
  scope+=(--in-diff "$lines")
else
  change="$("${here}/kit-diff.sh" in-diff)"
  read -r -a scope <<<"$change"
fi
exec "${here}/bounded.sh" "$@" ${scope[@]+"${scope[@]}"}
