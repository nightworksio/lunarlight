#!/usr/bin/env bash
# What SonarCloud holds on this pull request, or on main for a push to it,
# judged by sonar.py: any open issue fails, on either, and so does
# SonarCloud's quality gate for the analysis where it is not OK. An issue
# the owner marked Accepted or a false positive in SonarCloud is resolved
# there and is not asked for, so no list of exceptions is read here. It
# waits until SonarCloud's latest analysis of that pull request or branch
# is of COMMIT itself, so what it reads, the gate and the issues, is about
# that commit and not one pushed before it. An analysis that never reports
# fails too, and so does a project SonarCloud does not have or will not
# answer for: a check that read nothing has not passed.
set -euo pipefail

: "${PROJECT:?PROJECT is the SonarCloud project}"
: "${COMMIT:?COMMIT is the commit analysed}"

known=$(curl --proto '=https' --tlsv1.2 --silent --show-error --max-time 30 --retry 5 --retry-all-errors --output /dev/null --write-out '%{http_code}' \
  "https://sonarcloud.io/api/components/show?component=${PROJECT}")
if [[ "${known}" == 404 ]]; then
  echo "::error::SonarCloud has no project ${PROJECT}, so nothing was analysed and nothing was read. The project is the owner's to create, with automatic analysis on."
  exit 1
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
  sha=$(curl --proto '=https' --tlsv1.2 --fail --silent --show-error --max-time 30 "https://sonarcloud.io/${analysed}" \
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
curl --proto '=https' --tlsv1.2 --fail --silent --show-error --max-time 30 --retry 5 --retry-all-errors --output "${here}/gate.json" \
  "https://sonarcloud.io/api/qualitygates/project_status?projectKey=${PROJECT}&${scope}"

# Every issue SonarCloud holds as unresolved, a page of 500 at a time;
# SonarCloud gives no more than 10000 by this call.
issues="${here}/issues.json"
echo '[]' > "$issues"
for ((page = 1; page <= 20; page++)); do
  curl --proto '=https' --tlsv1.2 --fail --silent --show-error --max-time 30 --retry 5 --retry-all-errors --output "${here}/page.json" \
    "https://sonarcloud.io/api/issues/search?componentKeys=${PROJECT}&${scope}&resolved=false&ps=500&p=${page}"
  # An answer that is no page of issues was not read, and passes nothing.
  if ! jq --exit-status '(.issues | type == "array") and (.paging.total | type == "number")' \
    "${here}/page.json" > /dev/null; then
    echo "::error::SonarCloud's answer to the search for open issues (${scope}, page ${page}) is no page of issues."
    exit 1
  fi
  jq --slurp '.[0] + .[1].issues' "$issues" "${here}/page.json" > "${here}/next.json"
  mv "${here}/next.json" "$issues"
  [[ "$((page * 500))" -lt "$(jq '.paging.total' "${here}/page.json")" ]] || break
done

# sonar.py reads the issues and the gate as one object on its standard input.
jq --null-input --slurpfile issues "$issues" --slurpfile gate "${here}/gate.json" \
  '{issues: $issues[0], gate: $gate[0]}' | python3 "$(dirname "$0")/sonar.py"
