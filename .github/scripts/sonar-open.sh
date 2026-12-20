#!/usr/bin/env bash
# What SonarCloud holds on this pull request, or on main for a push to it,
# judged by sonar.py: SonarCloud's quality gate for the analysis, which
# fails where it is not OK; on main, an issue created since the last green
# run of this workflow on main, or a rule whose count rises past
# .github/sonar-baseline.json; on a pull request, any issue; and on either,
# not a rule's issues in the files the baseline names as approved for it by
# the owner. It waits until SonarCloud's latest analysis of that pull
# request or branch is of COMMIT itself, so what it reads, the gate and the
# issues, is about that commit and not one pushed before it. An analysis
# that never reports fails too: a check that read nothing has not passed.
#
# The last green run is asked of GitHub (GH_TOKEN, GITHUB_REPOSITORY), and
# where main has none, the time of BASE, the commit main was at before the
# push, stands in for it.
#
# Until SonarCloud has the project at all, a run says so and succeeds: the
# project is the owner's to create, and no pull request can. Only the answer
# "no such project" is read that way; any other failure to ask fails the run.
set -euo pipefail

: "${PROJECT:?PROJECT is the SonarCloud project}"
: "${COMMIT:?COMMIT is the commit analysed}"

known=$(curl --silent --show-error --max-time 30 --output /dev/null --write-out '%{http_code}' \
  "https://sonarcloud.io/api/components/show?component=${PROJECT}")
if [[ "${known}" == 404 ]]; then
  echo "::warning::SonarCloud has no project ${PROJECT} yet, so nothing was analysed and nothing was read. Create it with automatic analysis on, and this check starts to hold."
  exit 0
fi
if [[ "${known}" != 200 ]]; then
  echo "::error::SonarCloud answered ${known} when asked for the project ${PROJECT}."
  exit 1
fi

tries=${SONAR_TRIES:-90}
pause=${SONAR_PAUSE:-20}

if [[ -n "${PULL_REQUEST:-}" ]]; then
  scope="pullRequest=${PULL_REQUEST}"
  analysed="api/project_pull_requests/list?project=${PROJECT}"
  latest=".pullRequests[] | select(.key == \"${PULL_REQUEST}\") | .commit.sha"
else
  scope="branch=main"
  analysed="api/project_branches/list?project=${PROJECT}"
  latest='.branches[] | select(.isMain) | .commit.sha'
fi

sha=""
for ((try = 0; try < tries; try++)); do
  sha=$(curl --fail --silent --show-error --max-time 30 "https://sonarcloud.io/${analysed}" \
    | jq -r "${latest}" || true)
  if [[ "${sha}" == "${COMMIT}" ]]; then
    break
  fi
  sleep "${pause}"
done
if [[ "${sha}" != "${COMMIT}" ]]; then
  echo "::error::SonarCloud did not finish analysing ${COMMIT}; its latest analysis (${scope}) is of ${sha:-nothing}."
  exit 1
fi

here="$(mktemp -d)"
trap 'rm -rf "$here"' EXIT

# The quality gate as SonarCloud worked it out for the analysis of COMMIT.
curl --fail --silent --show-error --max-time 30 --output "${here}/gate.json" \
  "https://sonarcloud.io/api/qualitygates/project_status?projectKey=${PROJECT}&${scope}"

# Every open issue, a page of 500 at a time; SonarCloud gives no more than
# 10000 by this call.
issues="${here}/issues.json"
echo '[]' > "$issues"
for ((page = 1; page <= 20; page++)); do
  curl --fail --silent --show-error --max-time 30 --output "${here}/page.json" \
    "https://sonarcloud.io/api/issues/search?componentKeys=${PROJECT}&${scope}&resolved=false&ps=500&p=${page}"
  jq --slurp '.[0] + .[1].issues' "$issues" "${here}/page.json" > "${here}/next.json"
  mv "${here}/next.json" "$issues"
  [[ "$((page * 500))" -lt "$(jq '.paging.total' "${here}/page.json")" ]] || break
done

# sonar.py reads the issues and the gate as one object on its standard input.
judged() {
  jq --null-input --slurpfile issues "$issues" --slurpfile gate "${here}/gate.json" \
    '{issues: $issues[0], gate: $gate[0]}' | python3 "$(dirname "$0")/sonar.py" "$@"
}

if [[ -n "${PULL_REQUEST:-}" ]]; then
  judged
  exit
fi

github() {
  local path="$1"
  curl --fail --silent --show-error --max-time 30 -H "Authorization: Bearer ${GH_TOKEN:?GH_TOKEN reads the runs}" \
    "https://api.github.com/repos/${GITHUB_REPOSITORY:?}/${path}"
}
since=$(github "actions/workflows/sonar.yml/runs?branch=main&event=push&status=success&per_page=1" \
  | jq -r '.workflow_runs[0].updated_at // empty')
if [[ -z "${since}" ]]; then
  since=$(github "commits/${BASE:?BASE is the commit main was at before the push}" | jq -r '.commit.committer.date')
  echo "sonar: main has no green run of this workflow, so what was opened since ${BASE} (${since}) is new."
else
  echo "sonar: what was opened since the last green run on main ended (${since}) is new."
fi
judged --since "${since}"
