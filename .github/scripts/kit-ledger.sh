#!/usr/bin/env bash
# Fetches the ledger a push's mutants tier plans from (kit-ledger.py plan).
#
#   kit-ledger.sh <name> <directory>
#
# The backlog is the newest artifact <name> of a run on a branch BRANCHES
# names (space separated, main where it is unset) of this repository whose
# commit HEAD's history holds: what that push left unproven. BRANCHES is the
# branch pushed to and the default branch, so where the gate runs on a
# branch pushed to before the default branch takes its commits, the first
# push to it plans from the default branch's last ledger, and what a
# nightly run on the default branch proved counts too. It goes to <directory>/backlog, with its commit in
# `commit`. Each artifact <name>-proven made after it, of a commit HEAD's
# history holds, such as whole.yml's nightly share writes, goes to
# <directory>/proven-<id> the same way. It writes base=<the backlog's
# commit> to GITHUB_OUTPUT, the commit the push's own mutants are listed
# from, or base= where there is no backlog, and the caller falls back on
# its green base.
#
# It asks the API through `gh api`, or the command KIT_LEDGER_API names,
# and needs GH_TOKEN with `actions: read` and GITHUB_REPOSITORY.
set -euo pipefail

name="${1:?usage: kit-ledger.sh <name> <directory>}"
directory="${2:?usage: kit-ledger.sh <name> <directory>}"
branches="${BRANCHES:-main}"
read -r -a api <<<"${KIT_LEDGER_API:-gh api}"
mkdir -p "$directory"

# Each artifact of a name that is not expired, of a run on one of the
# branches of this repository rather than of a fork, newest first: id,
# commit, made.
listed() {
  "${api[@]}" "repos/${GITHUB_REPOSITORY:?}/actions/artifacts?name=${1}&per_page=100" |
    jq -r --arg branches "$branches" '[.artifacts[]
      | select((.expired | not) and (.workflow_run.head_branch | IN($branches | splits(" +")))
               and .workflow_run.head_repository_id == .workflow_run.repository_id)]
      | sort_by(.created_at) | reverse | .[] | "\(.id)\t\(.workflow_run.head_sha)\t\(.created_at)"'
}

# Unpacks an artifact into a directory, with the commit it was made at.
fetch() {
  local id="$1" commit="$2" into="$3" zip
  zip="$(mktemp)"
  "${api[@]}" "repos/${GITHUB_REPOSITORY}/actions/artifacts/${id}/zip" > "$zip"
  mkdir -p "$into"
  unzip -q -o "$zip" -d "$into"
  rm -f "$zip"
  echo "$commit" > "${into}/commit"
}

held() {
  local commit="$1"
  git cat-file -e "${commit}^{commit}" 2>/dev/null && git merge-base --is-ancestor "$commit" HEAD
}

base="" made=""
while IFS=$'\t' read -r id commit created; do
  [[ -n "$id" ]] || continue
  if held "$commit"; then
    fetch "$id" "$commit" "${directory}/backlog"
    base="$commit" made="$created"
    break
  fi
done < <(listed "$name")

if [[ -n "$base" ]]; then
  echo "kit-ledger: the backlog of ${base}, kept ${made}"
  while IFS=$'\t' read -r id commit created; do
    [[ -n "$id" && "$created" > "$made" ]] || continue
    if held "$commit"; then
      fetch "$id" "$commit" "${directory}/proven-${id}"
      echo "kit-ledger: what was proven at ${commit}, kept ${created}"
    fi
  done < <(listed "${name}-proven")
else
  echo "kit-ledger: no push to ${branches} kept a ledger that HEAD's history holds"
fi
echo "base=${base}" >> "${GITHUB_OUTPUT:-/dev/stdout}"
