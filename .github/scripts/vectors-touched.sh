#!/usr/bin/env bash
# An engine change brings its vectors (AGENTS.md, rule 4). Compares the tree
# with a base commit, and fails when an engine's src/ differs and its
# vectors/<component>/ does not.
#
# A change that cannot alter an answer says so in a commit message since the
# base, with a line `Vectors: unchanged, <why>`.
set -euo pipefail

base="${1:?usage: vectors-touched.sh <base commit>}"
cd "$(dirname "$0")/../.."

engines="$(cargo run --quiet --locked -p lunarlight-arch -- engines)"
if [[ -z "$engines" ]]; then
  echo "vectors-touched: lunarlight-arch named no engine, so nothing would be checked" >&2
  exit 1
fi

# Uncommitted and untracked changes count, so the check can be run before
# the commit as well as on a pull request.
changed="$(git diff --name-only "$base" --; git ls-files --others --exclude-standard)"
waived="$(git log --format=%B "${base}..HEAD" | grep -E '^Vectors: unchanged, .+' || true)"

missing=0
while IFS= read -r crate; do
  component="${crate#lunarlight-}"
  grep -q "^crates/${crate}/src/" <<<"$changed" || continue
  grep -q "^vectors/${component}/" <<<"$changed" && continue
  if [[ -n "$waived" ]]; then
    echo "vectors-touched: ${crate} changed without its vectors, and a commit says: ${waived}"
    continue
  fi
  echo "vectors-touched: crates/${crate}/src changed since ${base} and vectors/${component}/ did not; add or update a vector, or say \`Vectors: unchanged, <why>\` in a commit message" >&2
  missing=1
done <<<"$engines"
exit "$missing"
