#!/usr/bin/env bash
# Lists, beside each proof kit-ledger.sh fetched, the mutants of what changed
# since the commit it was made at, which that proof says nothing of:
#
#   kit-since.sh <ledger>
#
# Each <ledger>/proven-*/since.txt is what LIST, the tier's command that
# names the mutants of a change (kit-rust.yml's mutants-list), names with
# EVENT=push and BASE that commit, run in this directory. kit-ledger.py plan
# takes a mutant of a push's own change off what the push tests only where a
# proof names it and since.txt does not.
#
# Each commit is listed once, whatever the proofs made at it, and MOST of
# them, 20 by default, the newest, as a list takes some seconds. A proof
# whose list was not made, or whose command failed, has no since.txt, and
# then proves none of the change's own mutants: they are tested again.
set -euo pipefail

ledger="${1:?usage: kit-since.sh <ledger>}"
: "${LIST:?LIST is the command that names the mutants of a change}"

commits=()
for directory in "$ledger"/proven-*/; do
  [[ -f "${directory}commit" ]] || continue
  commits+=("$(<"${directory}commit")")
done
[[ "${#commits[@]}" -gt 0 ]] || exit 0

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
git rev-list --no-walk=sorted --end-of-options "${commits[@]}" > "${scratch}/commits"
while IFS= read -r commit; do
  if git diff --quiet --end-of-options "$commit" HEAD -- .; then
    : > "${scratch}/${commit}"
  elif ! EVENT=push BASE="$commit" env -u GH_TOKEN -u GITHUB_TOKEN bash -euo pipefail -c "$LIST" > "${scratch}/listing" < /dev/null; then
    echo "::warning::kit-since: what changed since ${commit} could not be listed, so its proof counts for no mutant of the change"
    continue
  else
    mv "${scratch}/listing" "${scratch}/${commit}"
  fi
  echo "kit-since: $(grep -c . "${scratch}/${commit}" || true) mutants of what changed since ${commit}"
done < <(head -n "${MOST:-20}" "${scratch}/commits")

for directory in "$ledger"/proven-*/; do
  [[ -f "${directory}commit" ]] || continue
  listed="${scratch}/$(<"${directory}commit")"
  if [[ -f "$listed" ]]; then
    cp "$listed" "${directory}since.txt"
  fi
done
