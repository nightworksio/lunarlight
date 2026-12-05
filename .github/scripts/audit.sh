#!/usr/bin/env bash
# cargo audit over each lockfile given, ignoring the advisories that the
# deny.toml beside it ignores, so one list holds them for both tools.
set -euo pipefail

cd "$(dirname "$0")/../.."

for lockfile in "$@"; do
  rules="$(dirname "$lockfile")/deny.toml"
  if [[ ! -f "$rules" ]]; then
    echo "audit: ${lockfile} has no deny.toml beside it to say which advisories it ignores" >&2
    exit 2
  fi
  # Read in a loop rather than with mapfile, which the bash macOS ships lacks,
  # and `just audit` runs this on a developer's machine too.
  args=(--deny warnings)
  while IFS= read -r id; do
    args+=(--ignore "$id")
  done < <(grep -o 'RUSTSEC-[0-9]*-[0-9]*' "$rules" || true)
  cargo audit "${args[@]}" --file "$lockfile"
done
