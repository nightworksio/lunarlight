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
# <name>-proven, of a run on one of BRANCHES, such as whole.yml's nightly
# share writes, and from <name>-pull, of a pull request's run, below. Either
# counts only where the run was of a branch of this repository, never a
# fork's, and where HEAD's history holds its commit, so the code that wrote
# it is code that landed. And it counts only where it was made after the
# backlog, or its commit follows the backlog's: what was proven before was
# taken off the backlog when it was made, and a mutant missed since is not
# proven by it.
#
# The runs of a pull request each kept what their own shards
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
# An artifact's name says nothing of who wrote it, so the API is asked which
# run did, and it is passed over unless that run is of its commit and
#
# - for the backlog, a push's, of the caller's workflow, which WORKFLOW_REF
#   names as `github.workflow_ref` writes it;
# - for <name>-pull, a pull request's, of that workflow;
# - for <name>-proven, one of a schedule or started by hand, of PROVEN_BY, the
#   file of the workflow that mutates elsewhere; where it is empty none is read.
#
# And a proof, each but the backlog, is refused where what decided it is not
# what decides this run: where anything below .github, the workflows, the
# actions and the scripts, differs between the commit it was made at and HEAD,
# or where a workflow of another repository that both runs called was at
# another commit in each.
# So a proof that CI code since reverted wrote is never taken. The tests of
# the scripts are let off, `.github/scripts/test_*.py` and the module only
# they read: no job that lists, tests or keeps a mutant runs one, so they
# decide no proof (test_kit_proofs.py holds it). This is the
# kit's own rule, and no caller's mutants-reached is asked of it.
#
# It asks the API through `gh api`, or the command KIT_LEDGER_API names,
# which takes `--paginate --slurp` before a path it reads every page of, and
# needs GH_TOKEN with `actions: read`, GITHUB_REPOSITORY and GITHUB_RUN_ID.
set -euo pipefail

name="${1:?usage: kit-ledger.sh <name> <directory>}"
directory="${2:?usage: kit-ledger.sh <name> <directory>}"
branches="${BRANCHES:-main}"
workflow="${WORKFLOW_REF:?WORKFLOW_REF is the workflow that calls the kit}"
workflow="${workflow%%@*}"
workflow="${workflow#"${GITHUB_REPOSITORY:?}"/}"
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
# a fork, and not of the run $3 names, newest first: id, commit, made, run.
listed() {
  ask --paginate --slurp "repos/${GITHUB_REPOSITORY:?}/actions/artifacts?name=${1}&per_page=100" |
    jq -r --arg branches "${2-}" --arg but "${3-}" '[.[].artifacts[]
      | select((.expired | not) and ($branches == "" or (.workflow_run.head_branch | IN($branches | splits(" +"))))
               and .workflow_run.head_repository_id == .workflow_run.repository_id
               and (.workflow_run.id | tostring) != $but)]
      | sort_by(.created_at) | reverse | .[] | "\(.id)\t\(.workflow_run.head_sha)\t\(.created_at)\t\(.workflow_run.id)"'
}

# Whether a run is of a commit, of one of the events named and of a workflow's
# file, whose path the API may write with the ref it was read at.
made_by() {
  local run="$1" commit="$2" events="$3" file="$4"
  if ask "repos/${GITHUB_REPOSITORY}/actions/runs/${run}" |
    jq -e --arg commit "$commit" --arg events "$events" --arg file "$file" '
      .head_sha == $commit and (.event | IN($events | splits(" +"))) and (.path | split("@")[0]) == $file' > /dev/null; then
    return
  fi
  echo "kit-ledger: run ${run} at ${commit} is no run of ${file:-a workflow} by ${events// / or }, so what it kept is passed over"
  return 1
}

# The workflows of other repositories a run called, each at its commit.
borrowed() {
  ask "repos/${GITHUB_REPOSITORY}/actions/runs/${1}" |
    jq -c --arg own "${GITHUB_REPOSITORY}/" '
      if has("id") then [.referenced_workflows[]? | select(.path | startswith($own) | not) | [.path, .sha]] | sort
      else error("no run") end'
}

# Whether each workflow of another repository that both a run and this one
# called was at one commit. A nightly run calls others than a push's does.
elsewhere() {
  local theirs="$1"
  jq -ne --argjson theirs "$theirs" --argjson ours "$ours" \
    '[$theirs[] as [$path, $sha] | $ours[] | select(.[0] == $path and .[1] != $sha)] == []' > /dev/null
}

# What is below .github, but for the tests of the scripts, which decide no
# proof.
deciding=(":/.github" ":(top,exclude,glob).github/scripts/test_*.py" ":(top,exclude).github/scripts/kit_train_case.py")

# Whether what decided a proof a run made at a commit is what decides this run.
decided() {
  local run="$1" commit="$2" theirs
  [[ -n "${ours:=$(borrowed "${GITHUB_RUN_ID:?}" || true)}" ]] || return 1
  if theirs="$(borrowed "$run")" && elsewhere "$theirs" &&
    git diff --quiet --end-of-options "$commit" HEAD -- "${deciding[@]}"; then
    return
  fi
  echo "kit-ledger: what decides a proof under .github, or a workflow called, is not what it was at ${commit}, so what run ${run} proved is not taken"
  return 1
}
ours=""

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
  local id head created run into checked taken=0
  while IFS=$'\t' read -r id head created run; do
    [[ -n "$id" && "$taken" -lt "${MOST:-20}" ]] || continue
    held "$head" "${PULL_HEAD:-HEAD}" || continue
    if [[ -z "${PULL_HEAD:-}" ]] && ! { [[ -n "$made" && "$created" > "$made" ]] || follows "$head"; }; then
      continue
    fi
    made_by "$run" "$head" pull_request "$workflow" || continue
    into="${directory}/proven-${id}"
    fetch "$id" "$head" "$into" || true
    checked="$(cat "${into}/checked" 2>/dev/null || true)"
    if ! merged "$checked" "$head"; then
      echo "kit-ledger: the run of ${head} names no merge it is known to have checked, so what it proved is not taken"
      rm -rf "$into"
    elif ! decided "$run" "$checked"; then
      rm -rf "$into"
    else
      echo "$checked" > "${into}/commit"
      : > "${into}/pull"
      taken=$((taken + 1))
      echo "kit-ledger: what the run of ${head} proved at the merge ${checked}, kept ${created}"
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
while IFS=$'\t' read -r id commit created run; do
  [[ -n "$id" ]] || continue
  if held "$commit" && made_by "$run" "$commit" push "$workflow"; then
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

# Fetches each proof of a night listed on stdin that counts.
proofs() {
  local id commit created run
  while IFS=$'\t' read -r id commit created run; do
    [[ -n "$id" ]] || continue
    held "$commit" || continue
    if [[ -n "$made" && "$created" > "$made" ]] || follows "$commit"; then
      made_by "$run" "$commit" "schedule workflow_dispatch" "${PROVEN_BY:-}" || continue
      decided "$run" "$commit" || continue
      fetch "$id" "$commit" "${directory}/proven-${id}"
      echo "kit-ledger: what was proven at ${commit}, kept ${created}"
    fi
  done
}

proofs < <(listed "${name}-proven" "$branches")
pulls < <(listed "${name}-pull")
if [[ -n "$base" ]]; then
  echo "kit-ledger: the backlog of ${base}, kept ${made}"
else
  echo "kit-ledger: no push to ${branches} kept a ledger that HEAD's history holds"
fi
echo "base=${base}" >> "${GITHUB_OUTPUT:-/dev/stdout}"
