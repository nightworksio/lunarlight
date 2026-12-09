#!/usr/bin/env bash
# How a tier of the kit ended. Each check of a tier's job runs with
# `continue-on-error`, so every one of them runs and is reported; this, the
# job's last check, reads their outcomes from STEPS, the JSON of the job's
# `steps` context, and writes `outcome=success` or `outcome=failure` to the
# step's outputs. It fails where one failed, unless SOFT is `true`: a
# workflow that holds the kit to a project meant to fail it reads the
# outcome, and the job passes either way.
set -euo pipefail

failed="$(jq -r '[to_entries[] | select(.value.outcome == "failure") | .key] | join(" ")' <<<"${STEPS:-{\}}")"
if [[ -z "$failed" ]]; then
  echo "outcome=success" >> "${GITHUB_OUTPUT:-/dev/stdout}"
  echo "kit: every check of the tier passed"
  exit 0
fi
echo "outcome=failure" >> "${GITHUB_OUTPUT:-/dev/stdout}"
if [[ "${SOFT:-false}" == true ]]; then
  echo "kit: ${failed} failed, and the job passes, as it was asked to"
  exit 0
fi
echo "::error::kit: ${failed} failed"
exit 1
