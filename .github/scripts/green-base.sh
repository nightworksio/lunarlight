#!/usr/bin/env bash
# The commit a push's job is held against: the merge base of HEAD with the
# newest commit pushed to a branch BRANCHES names where every job JOBS names
# passed, so what one push leaves red is asked again of the next, until a
# run passes. Where no run of the last RUNS pushes to each passed, the
# fallback is printed, and where it is no commit of this history either,
# nothing: the job then takes everything.
#
#   green-base.sh <jobs> <fallback>
#
# Where ANSWERED is `yes`, a run counts where every job JOBS names answered,
# passed or failed, and not only where each passed. That is for a job whose
# answer for a commit cannot change, such as whether each commit builds: a
# commit one run found broken stays broken, and asking it again would hold
# every later push to it, so the base moves past it, and only what a run
# cancelled, timed out or skipped never answered is asked again.
#
# Where SKIPPED is set, a run counts too where every job SKIPPED names was
# skipped, every job DECIDES names, which said so, passed, and nothing
# cancelled the run. That is for a push that lands a commit its pull
# request's run answered for, whose jobs are passed over: the
# pull request answered for that commit, so what the next push asks starts
# there and not at the last push that ran the job itself.
#
# JOBS is an extended regular expression a job's whole name matches, such as
# `php [0-9.]+` for every PHP job of a matrix. WORKFLOW is the workflow's
# file (ci.yml by default), and the run asking (GITHUB_RUN_ID) is not read.
# BRANCHES is the branch pushed to and the default branch, space separated
# (main where it is unset), each read once. Where a project pushes to its
# default branch, as Lunarlight's batches go to main, the two are one, and
# the base is the last commit of it where the jobs passed. Where a project
# runs its gate on a branch pushed to before the default branch takes its
# commits, a commit that passed on either is green, and the first push to a
# new branch builds on the default branch's last green run.
# It asks the API through `gh api`, or the command GREEN_BASE_API names, which
# takes `--paginate --slurp` before a path whose every page it reads, and
# needs GH_TOKEN with `actions: read` and GITHUB_REPOSITORY.
set -euo pipefail

jobs="${1:?usage: green-base.sh <jobs> <fallback>}"
fallback="${2-}"
repository="${GITHUB_REPOSITORY:?}"
read -r -a branches <<<"${BRANCHES:-main}"
workflow="${WORKFLOW:-ci.yml}"
runs="${RUNS:-20}"
read -r -a api <<<"${GREEN_BASE_API:-gh api}"
answers='["success"]'
said=passed
if [[ "${ANSWERED:-}" == yes ]]; then
  answers='["success","failure"]'
  said=answered
fi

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

# The runs of every branch, each once, the newest first: a run's id grows
# with the order the runs were made in.
listed="$(printf '%s\n' "${branches[@]}" | sort -u | while read -r branch; do
  ask "repos/${repository}/actions/workflows/${workflow}/runs?branch=${branch}&event=push&per_page=${runs}"
done | jq -s '[.[].workflow_runs[]] | unique_by(.id) | reverse')"
while IFS=$'\t' read -r id sha ended; do
  [[ "$id" != "${GITHUB_RUN_ID:-}" ]] || continue
  git cat-file -e "${sha}^{commit}" 2>/dev/null || continue
  # Every page of the run's jobs: a run of many shards holds more than a page
  # does, and a job on a later page is as much the run's. A page is of 30,
  # since GitHub gives up on 100 jobs of a run that was asked again in part,
  # every time, with a 502 after ten seconds.
  answer="$(ask --paginate --slurp "repos/${repository}/actions/runs/${id}/jobs?filter=latest&per_page=30")"
  passed="$(jq --arg jobs "^(${jobs})$" --argjson answers "$answers" \
    '[.[].jobs[] | select(.name | test($jobs))] | length > 0 and all(.conclusion | IN($answers[]))' <<<"$answer")"
  how="$said"
  if [[ "$passed" != true && -n "${SKIPPED:-}" && "$ended" != cancelled ]]; then
    how="passed over as answered"
    passed="$(jq --arg skipped "^(${SKIPPED})$" --arg decides "^(${DECIDES:?DECIDES names the jobs that say what is skipped})$" '
      def ended($jobs; $as): [.[].jobs[] | select(.name | test($jobs))] | length > 0 and all(.conclusion == $as);
      ended($skipped; "skipped") and ended($decides; "success")' <<<"$answer")"
  fi
  if [[ "$passed" == true ]]; then
    echo "green-base: ${jobs} ${how} on ${sha}" >&2
    git merge-base "$sha" HEAD
    exit 0
  fi
done < <(jq -r --arg repository "$repository" \
  '.[] | select(.head_repository.full_name == $repository) | "\(.id)\t\(.head_sha)\t\(.conclusion)"' <<<"$listed")

if [[ -n "$fallback" ]] && git cat-file -e "${fallback}^{commit}" 2>/dev/null; then
  echo "green-base: ${jobs} ${said} in none of the last ${runs} pushes, so the base is ${fallback}" >&2
  echo "$fallback"
else
  echo "green-base: ${jobs} ${said} in none of the last ${runs} pushes, and there is no fallback, so everything is taken" >&2
fi
