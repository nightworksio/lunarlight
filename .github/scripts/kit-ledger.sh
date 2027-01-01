#!/usr/bin/env bash
# Fetches the ledger a mutants tier plans from (kit-ledger.py plan): a push's,
# and with PULL, a pull request's.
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
# PULL is the number of the pull request the run is of. Its earlier runs each
# kept what was proven of the whole change at the tree they checked, the merge
# with the base, as <name>-pull-<PULL>, with that merge's commit in `checked`:
# what the run proved and what it took over from the run before it. The newest
# one that can be held to HEAD goes to <directory>/proven-<id>, and there is
# no backlog. PULL_BRANCH is the pull request's own branch, and a fork's run
# is never read. HEAD need not hold the commit, so a rebase and a base that
# moved are judged as any change is, by the two trees, in the commit's place.
# Beside it, in `reached.txt`, is what the difference of the two trees can
# make a test answer otherwise: REACHED, the caller's command
# (mutants-reached), run here with BASE that commit, prints the start of the
# path of each file whose mutants that is, `.` for every one. Without a
# REACHED any difference is taken to reach every one. Where the commit can no
# longer be had, or REACHED fails, the proof is not taken, and where none is,
# the run takes the change whole.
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

# Whether a commit is here, or the remote still gives it: GitHub keeps the
# merge a run checked, which no branch holds once the pull request is pushed
# again. The checkout keeps no credentials, so git is told the token, in its
# environment, where no other process reads it.
had() {
  local commit="$1"
  git cat-file -e "${commit}^{commit}" 2>/dev/null && return
  GIT_TERMINAL_PROMPT=0 GIT_CONFIG_COUNT=1 \
    GIT_CONFIG_KEY_0="http.${GITHUB_SERVER_URL:-https://github.com}/.extraheader" \
    GIT_CONFIG_VALUE_0="AUTHORIZATION: basic $(printf 'x-access-token:%s' "${GH_TOKEN:-}" | base64 | tr -d '\n')" \
    git fetch --quiet --no-tags origin "$commit" && git cat-file -e "${commit}^{commit}" 2>/dev/null
}

# What the change since a commit can make a test answer otherwise.
reached() {
  local commit="$1"
  if [[ -n "${REACHED:-}" ]]; then
    BASE="$commit" bash -euo pipefail -c "$REACHED" < /dev/null
  elif ! git diff --quiet --end-of-options "$commit" HEAD; then
    echo .
  fi
}

# Whether the proof of an earlier run of the pull request, unpacked into a
# directory, can be held to HEAD, and what of it cannot.
stands() {
  local into="$1" checked=""
  [[ ! -f "${into}/checked" ]] || checked="$(<"${into}/checked")"
  if [[ ! "$checked" =~ ^[0-9a-f]{40,64}$ ]] || ! had "$checked"; then
    echo "kit-ledger: the tree an earlier run checked, ${checked:-which it did not name}, cannot be had"
    return 1
  fi
  if ! reached "$checked" > "${into}/reached.txt"; then
    echo "::warning::kit-ledger: what changed since ${checked} could not be told, so what was proven there is not taken"
    return 1
  fi
  echo "$checked" > "${into}/commit"
}

if [[ -n "${PULL:-}" ]]; then
  found=""
  while IFS=$'\t' read -r id commit created; do
    [[ -n "$id" ]] || continue
    into="${directory}/proven-${id}"
    if fetch "$id" "$commit" "$into" && stands "$into"; then
      found="$(<"${into}/commit")"
      echo "kit-ledger: what earlier runs of #${PULL} proved, kept ${created} at ${found}; what changed since reaches $(grep -c . "${into}/reached.txt" || true) paths"
      break
    fi
    rm -rf "$into"
  done < <(listed "${name}-pull-${PULL}" "${PULL_BRANCH:?}" | sed -n "1,${MOST:-5}p")
  [[ -n "$found" ]] || echo "kit-ledger: no earlier run of #${PULL} left a proof to take, so its change is taken whole"
  echo "base=" >> "${GITHUB_OUTPUT:-/dev/stdout}"
  exit 0
fi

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
