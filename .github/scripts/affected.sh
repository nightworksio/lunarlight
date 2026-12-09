#!/usr/bin/env bash
# What a push reaches since BASE, as step outputs for the jobs that follow
# it: `lunarlight-arch affected` over the paths that changed, written as
# <name>-everything (true or false) and <name>-php, <name>-ts and
# <name>-vectors, each the components it names, space separated. With no
# base, as on a nightly run, everything is reached.
#
#   affected.sh <name> [<base>]
#   affected.sh --outputs <name> < reach    the outputs of a reach, as written
set -euo pipefail

# The step outputs of the reach on stdin.
outputs() {
  local name="$1" reach
  reach="$(cat)"
  if grep -qx everything <<<"$reach"; then
    echo "${name}-everything=true"
  else
    echo "${name}-everything=false"
  fi
  for kind in php ts vectors; do
    echo "${name}-${kind}=$(sed -n "s/^${kind} //p" <<<"$reach" | tr '\n' ' ' | sed 's/ $//')"
  done
}

if [[ "${1:-}" == --outputs ]]; then
  outputs "${2:?name the outputs}"
  exit
fi

cd "$(dirname "$0")/../.."
name="${1:?usage: affected.sh <name> [<base>]}"
base="${2:-}"
if [[ -z "$base" ]]; then
  reach=everything
else
  reach="$(git diff --name-only "$base" HEAD | cargo run --quiet --locked -p lunarlight-arch -- affected)"
fi
echo "affected: since ${base:-the start}, the change reaches:"
while IFS= read -r line; do
  echo "  ${line}"
done <<<"${reach:-nothing}"
outputs "$name" <<<"$reach" >> "${GITHUB_OUTPUT:-/dev/stdout}"
