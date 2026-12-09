#!/usr/bin/env bash
# How a tier of the kit ended. Each check of a tier's job runs with
# `continue-on-error`, so every one of them runs and is reported; this, the
# job's last check, reads their outcomes from STEPS, the JSON of the job's
# `steps` context, and writes `outcome=success` or `outcome=failure` to the
# step's outputs, and `failed=` the ids of the steps that failed, sorted and
# space separated, `run` written `run:<DETAIL>` where DETAIL says more of
# how the tier's commands failed.
#
# It fails where one failed, unless SOFT is `true` and every step that
# failed is one of the tier's checks, which CHECKS names (`run checks` by
# default): a workflow that holds the kit to a project meant to fail it
# reads the outcome and the steps, and the job passes either way. A step
# that is not a check, such as one that sets the job up, fails the job even
# then, so the kit's own failure never passes for the failure a project
# was meant to show.
set -euo pipefail

failed="$(jq -r '[to_entries[] | select(.value.outcome == "failure") | .key] | sort | join(" ")' <<<"${STEPS:-{\}}")"
if [[ -z "$failed" ]]; then
  printf 'outcome=success\nfailed=\n' >> "${GITHUB_OUTPUT:-/dev/stdout}"
  echo "kit: every check of the tier passed"
  exit 0
fi
read -r -a checks <<<"${CHECKS:-run checks}"
named=() others=()
for id in $failed; do
  [[ "$id" == run && -n "${DETAIL:-}" ]] && named+=("run:${DETAIL}") || named+=("$id")
  [[ " ${checks[*]} " == *" ${id} "* ]] || others+=("$id")
done
printf 'outcome=failure\nfailed=%s\n' "${named[*]}" >> "${GITHUB_OUTPUT:-/dev/stdout}"
if [[ "${SOFT:-false}" == true && "${#others[@]}" -eq 0 ]]; then
  echo "kit: ${named[*]} failed, and the job passes, as it was asked to"
  exit 0
fi
if [[ "${#others[@]}" -gt 0 ]]; then
  echo "::error::kit: ${others[*]} failed, which is no check of the tier but the kit's own step"
fi
echo "::error::kit: ${named[*]} failed"
exit 1
