#!/usr/bin/env bash
# The commit a tier of the kit holds a change against, written to the step's
# outputs as <name>=<commit>, or <name>= where the tier takes everything.
#
#   kit-base.sh <name> <jobs>
#
# A pull request is held against its base (BASE), and a push against the
# last commit where every job <jobs> names passed (green-base.sh, with the
# push's own base, BEFORE, to fall back on), so what one push leaves red is
# asked again of the next. The mutants tier starts from the ledger the last
# push kept where there is one (kit-ledger.sh), and from this where there
# is none. Any other run, and one where EVERYTHING is
# `true`, takes everything. EVENT is the event's name. The workflow whose
# runs are read is the one WORKFLOW_REF names, as `github.workflow_ref`
# writes it, which in a reusable workflow is its caller's.
set -euo pipefail

name="${1:?usage: kit-base.sh <name> <jobs>}"
jobs="${2:?usage: kit-base.sh <name> <jobs>}"

base=""
if [[ "${EVERYTHING:-false}" != true ]]; then
  case "${EVENT:-}" in
    pull_request) base="${BASE:-}" ;;
    push)
      workflow="${WORKFLOW_REF:?WORKFLOW_REF names the workflow whose runs are read}"
      workflow="${workflow%%@*}"
      base="$(WORKFLOW="${workflow##*/}" "$(dirname "$0")/green-base.sh" "$jobs" "${BEFORE:-}")"
      ;;
    *) ;;
  esac
fi
echo "kit: ${name} is held against ${base:-nothing, so it takes everything}"
echo "${name}=${base}" >> "${GITHUB_OUTPUT:-/dev/stdout}"
