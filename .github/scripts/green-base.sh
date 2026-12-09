#!/usr/bin/env bash
# The commit a push's job is held against: the merge base of HEAD with the
# newest commit on main where every job JOBS names passed, so what one push
# leaves red is asked again of the next, until a run passes. Where no run of
# the last RUNS pushes passed, the fallback is printed, and where it is no
# commit of this history either, nothing: the job then takes everything.
#
#   green-base.sh <jobs> <fallback>
#
# JOBS is an extended regular expression a job's whole name matches, such as
# `php [0-9.]+` for every PHP job of a matrix. WORKFLOW is the workflow's
# file (ci.yml by default), and the run asking (GITHUB_RUN_ID) is not read.
# It asks the API through `gh api`, or the command GREEN_BASE_API names, and
# needs GH_TOKEN with `actions: read` and GITHUB_REPOSITORY.
set -euo pipefail

jobs="${1:?usage: green-base.sh <jobs> <fallback>}"
fallback="${2-}"
workflow="${WORKFLOW:-ci.yml}"
runs="${RUNS:-20}"
read -r -a api <<<"${GREEN_BASE_API:-gh api}"

listed="$("${api[@]}" "repos/${GITHUB_REPOSITORY:?}/actions/workflows/${workflow}/runs?branch=main&event=push&per_page=${runs}")"
while IFS=$'\t' read -r id sha; do
  [[ "$id" != "${GITHUB_RUN_ID:-}" ]] || continue
  git cat-file -e "${sha}^{commit}" 2>/dev/null || continue
  answer="$("${api[@]}" "repos/${GITHUB_REPOSITORY}/actions/runs/${id}/jobs?filter=latest&per_page=100")"
  passed="$(jq --arg jobs "^(${jobs})$" \
    '[.jobs[] | select(.name | test($jobs))] | length > 0 and all(.conclusion == "success")' <<<"$answer")"
  if [[ "$passed" == true ]]; then
    echo "green-base: ${jobs} passed on ${sha}" >&2
    git merge-base "$sha" HEAD
    exit 0
  fi
done < <(jq -r '.workflow_runs[] | select(.head_repository.full_name == "'"${GITHUB_REPOSITORY}"'") | "\(.id)\t\(.head_sha)"' <<<"$listed")

if [[ -n "$fallback" ]] && git cat-file -e "${fallback}^{commit}" 2>/dev/null; then
  echo "green-base: ${jobs} passed in none of the last ${runs} pushes, so the base is ${fallback}" >&2
  echo "$fallback"
else
  echo "green-base: ${jobs} passed in none of the last ${runs} pushes, and there is no fallback, so everything is taken" >&2
fi
