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
# nightly run on the default branch proved counts too. It goes to
# <directory>/backlog, with its commit in `commit`. It writes base=<the
# backlog's commit> to GITHUB_OUTPUT, the commit the push's own mutants are
# listed from, or base= where there is no backlog, and the caller falls
# back on its green base, which FALLBACK names.
#
# What was proven since goes to <directory>/proven-<id> the same way, from
# two artifacts:
#
#   <name>-proven    of a run on one of BRANCHES, such as whole.yml's nightly
#                    share writes;
#   <name>-checked   of a pull request's run, on whatever branch.
#
# Either counts only where the run was of a branch of this repository, never
# a fork's, and where HEAD's history holds its commit, so the code that wrote
# it is code that landed. And it counts only where it was made after the
# backlog, or its commit follows the backlog's: what was proven before was
# taken off the backlog when it was made, and a mutant missed since is not
# proven by it.
#
# It asks the API through `gh api`, or the command KIT_LEDGER_API names,
# which takes `--paginate --slurp` before a path it reads every page of, and
# needs GH_TOKEN with `actions: read` and GITHUB_REPOSITORY.
set -euo pipefail

name="${1:?usage: kit-ledger.sh <name> <directory>}"
directory="${2:?usage: kit-ledger.sh <name> <directory>}"
branches="${BRANCHES:-main}"
read -r -a api <<<"${KIT_LEDGER_API:-gh api}"
mkdir -p "$directory"

# What the API answers, asked three times at most, PAUSE seconds apart (5 by
# default), so an answer it fails to give once turns no job red.
ask() {
  local answer try
  answer="$(mktemp)"
  for try in 1 2 3; do
    if "${api[@]}" "$@" > "$answer"; then
      cat "$answer"
      rm -f "$answer"
      return
    fi
    [[ "$try" -eq 3 ]] || sleep "${PAUSE:-5}"
  done
  rm -f "$answer"
  return 1
}

# Each artifact of a name that is not expired, of a run on one of the
# branches named, or on any where none is, of this repository rather than of
# a fork, newest first: id, commit, made.
listed() {
  ask --paginate --slurp "repos/${GITHUB_REPOSITORY:?}/actions/artifacts?name=${1}&per_page=100" |
    jq -r --arg branches "${2-}" '[.[].artifacts[]
      | select((.expired | not) and ($branches == "" or (.workflow_run.head_branch | IN($branches | splits(" +"))))
               and .workflow_run.head_repository_id == .workflow_run.repository_id)]
      | sort_by(.created_at) | reverse | .[] | "\(.id)\t\(.workflow_run.head_sha)\t\(.created_at)"'
}

# Unpacks an artifact into a directory, with the commit it was made at.
fetch() {
  local id="$1" commit="$2" into="$3" zip
  zip="$(mktemp)"
  ask "repos/${GITHUB_REPOSITORY}/actions/artifacts/${id}/zip" > "$zip"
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
done < <(listed "$name" "$branches")

# Whether a commit of HEAD's history follows the one the push's own mutants
# are listed from.
since="${base:-${FALLBACK:-}}"
follows() {
  local commit="$1"
  [[ -n "$since" && "$commit" != "$since" ]] && git merge-base --is-ancestor "$since" "$commit" 2>/dev/null
}

# Fetches each proof listed on stdin that counts.
proofs() {
  local id commit created
  while IFS=$'\t' read -r id commit created; do
    [[ -n "$id" ]] || continue
    held "$commit" || continue
    if [[ -n "$made" && "$created" > "$made" ]] || follows "$commit"; then
      fetch "$id" "$commit" "${directory}/proven-${id}"
      echo "kit-ledger: what was proven at ${commit}, kept ${created}"
    fi
  done
}

proofs < <(listed "${name}-proven" "$branches")
proofs < <(listed "${name}-checked")
if [[ -n "$base" ]]; then
  echo "kit-ledger: the backlog of ${base}, kept ${made}"
else
  echo "kit-ledger: no push to ${branches} kept a ledger that HEAD's history holds"
fi
echo "base=${base}" >> "${GITHUB_OUTPUT:-/dev/stdout}"
