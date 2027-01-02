#!/usr/bin/env bash
# Says, beside each proof of an earlier run of a pull request kit-ledger.sh
# fetched (its file `pull`), what changed since the merge it was made at can
# make a test answer otherwise:
#
#   kit-reached.sh <ledger>
#
# Each such <ledger>/proven-*/reached.txt is what REACHED, the caller's command
# (mutants-reached), prints, run at the repository's root with BASE that
# commit: the start of the path of each file whose mutants that is, `.` for
# every one. Without a REACHED any difference reaches every one. The two trees
# are compared, so a base that moved and a rebase are judged as any change is.
# A proof whose commit REACHED fails for, or which is past the newest MOST, 20
# by default, has no reached.txt, and then proves nothing.
#
# REACHED is the caller's code, which the change itself may write. So this is
# run in a step that is given no token, and takes the names a token goes by
# out of the command's environment all the same.
set -euo pipefail

ledger="${1:?usage: kit-reached.sh <ledger>}"

commits=()
for directory in "$ledger"/proven-*/; do
  [[ -f "${directory}pull" ]] || continue
  commits+=("$(<"${directory}commit")")
done
[[ "${#commits[@]}" -gt 0 ]] || exit 0

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
root="$(git rev-parse --show-toplevel)"

reached() {
  local commit="$1"
  if [[ -n "${REACHED:-}" ]]; then
    (cd "$root" && BASE="$commit" env -u GH_TOKEN -u GITHUB_TOKEN bash -euo pipefail -c "$REACHED" < /dev/null)
  elif ! git -C "$root" diff --quiet --end-of-options "$commit" HEAD; then
    echo .
  fi
}

git rev-list --no-walk=sorted --end-of-options "${commits[@]}" > "${scratch}/commits"
while IFS= read -r commit; do
  if reached "$commit" > "${scratch}/listing"; then
    mv "${scratch}/listing" "${scratch}/${commit}"
    echo "kit-reached: what changed since ${commit} reaches $(grep -c . "${scratch}/${commit}" || true) paths"
  else
    echo "::warning::kit-reached: what changed since ${commit} could not be told, so what was proven there is not taken"
  fi
done < <(head -n "${MOST:-20}" "${scratch}/commits")

for directory in "$ledger"/proven-*/; do
  [[ -f "${directory}pull" ]] || continue
  said="${scratch}/$(<"${directory}commit")"
  if [[ -f "$said" ]]; then
    cp "$said" "${directory}reached.txt"
  fi
done
