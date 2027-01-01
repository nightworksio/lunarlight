#!/usr/bin/env bash
# Fetches the ledger a mutants tier plans from (kit-ledger.py plan): a push's,
# and with PULL_HEAD, a pull request's.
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
# The runs of a pull request before its last each kept what their own shards
# proved, at the merge with the base they checked, as <name>-pull, with that
# merge's commit in `checked`. With PULL_HEAD, the head of the pull request the
# run is of, those of its branch, PULL_BRANCH, are fetched and nothing else;
# a push fetches those of every pull request, beside the rest, where they
# count by the same rule of when they were made. Each is taken only where
#
# - its run was of a commit the history of PULL_HEAD, or of HEAD on a push,
#   holds, so the code that wrote it is code that lands: what a forced push
#   dropped proves nothing;
# - `checked` is the merge that run tested, and not what the artifact says it
#   is: the API answers that its parents are a commit of HEAD's history and the
#   run's own head, and its tree is the one git makes of merging the two.
#
# It goes to <directory>/proven-<id> with that merge as its commit, and with a
# file `pull`, by which kit-reached.sh judges it. A merge that can no longer be
# had proves nothing. Where no run counts, the change is taken whole.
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
# a fork, and not of the run $3 names, newest first: id, commit, made.
listed() {
  ask --paginate --slurp "repos/${GITHUB_REPOSITORY:?}/actions/artifacts?name=${1}&per_page=100" |
    jq -r --arg branches "${2-}" --arg but "${3-}" '[.[].artifacts[]
      | select((.expired | not) and ($branches == "" or (.workflow_run.head_branch | IN($branches | splits(" +"))))
               and .workflow_run.head_repository_id == .workflow_run.repository_id
               and (.workflow_run.id | tostring) != $but)]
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
  # What is said of a proof here is said by these scripts, never by what
  # wrote the artifact.
  rm -f "${into}/since.txt" "${into}/reached.txt" "${into}/pull"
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

# Whether the history of a commit, HEAD by default, holds another.
held() {
  local commit="$1" in="${2:-HEAD}"
  git cat-file -e "${commit}^{commit}" 2>/dev/null && git merge-base --is-ancestor "$commit" "$in"
}

# Whether a commit is the merge a pull request's run of `head` checked.
merged() {
  local commit="$1" head="$2" parents base second more tree
  [[ "$commit" =~ ^[0-9a-f]{40,64}$ ]] || return 1
  parents="$(ask "repos/${GITHUB_REPOSITORY}/git/commits/${commit}" | jq -r '[.parents[].sha] | join(" ")')" || return 1
  read -r base second more <<<"$parents"
  [[ -n "$base" && "$second" == "$head" && -z "$more" ]] && held "$base" && had "$commit" || return 1
  tree="$(git merge-tree --write-tree "$base" "$head" 2>/dev/null)" || return 1
  [[ "$tree" == "$(git rev-parse "${commit}^{tree}")" ]]
}

# Fetches each proof of an earlier run of a pull request listed on stdin that
# counts, the newest MOST of them, 20 by default.
pulls() {
  local id head created into checked taken=0
  while IFS=$'\t' read -r id head created; do
    [[ -n "$id" && "$taken" -lt "${MOST:-20}" ]] || continue
    held "$head" "${PULL_HEAD:-HEAD}" || continue
    if [[ -z "${PULL_HEAD:-}" ]] && ! { [[ -n "$made" && "$created" > "$made" ]] || follows "$head"; }; then
      continue
    fi
    into="${directory}/proven-${id}"
    fetch "$id" "$head" "$into" || true
    checked="$(cat "${into}/checked" 2>/dev/null || true)"
    if merged "$checked" "$head"; then
      echo "$checked" > "${into}/commit"
      : > "${into}/pull"
      taken=$((taken + 1))
      echo "kit-ledger: what the run of ${head} proved at the merge ${checked}, kept ${created}"
    else
      echo "kit-ledger: the run of ${head} names no merge it is known to have checked, so what it proved is not taken"
      rm -rf "$into"
    fi
  done
  echo "kit-ledger: ${taken} earlier runs of a pull request are taken"
}

if [[ -n "${PULL_HEAD:-}" ]]; then
  # Not what this very run kept when it was started before: started again
  # whole, it proves its own again, in the place of what it kept.
  pulls < <(listed "${name}-pull" "${PULL_BRANCH:?}" "${GITHUB_RUN_ID:-}")
  echo "base=" >> "${GITHUB_OUTPUT:-/dev/stdout}"
  exit 0
fi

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
pulls < <(listed "${name}-pull")
if [[ -n "$base" ]]; then
  echo "kit-ledger: the backlog of ${base}, kept ${made}"
else
  echo "kit-ledger: no push to ${branches} kept a ledger that HEAD's history holds"
fi
echo "base=${base}" >> "${GITHUB_OUTPUT:-/dev/stdout}"
