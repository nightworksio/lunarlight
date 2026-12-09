#!/usr/bin/env bash
# The shared vectors of every component a change since BASE reaches, through
# every implementation that exists (vectors/run.sh), as `lunarlight-arch
# affected` names them (affected.sh); every component's with no BASE, as on
# a nightly run, and where the change reaches every check.
#
#   vectors-reached.sh [<base>]
set -euo pipefail

cd "$(dirname "$0")/../.."
reach="$(mktemp)"
trap 'rm -f "$reach"' EXIT
GITHUB_OUTPUT="$reach" .github/scripts/affected.sh vectors "${1:-}"
if [[ "$(sed -n 's/^vectors-everything=//p' "$reach")" == true ]]; then
  vectors/run.sh
else
  VECTORS_ONLY="$(sed -n 's/^vectors-vectors=//p' "$reach")" vectors/run.sh
fi
