#!/usr/bin/env bash
# Every commit since SINCE ends with its author's sign-off, the
# `Signed-off-by: Name <address>` line that certifies the Developer
# Certificate of Origin for the change (CONTRIBUTING.md). Exit 0 when each
# has one, 1 naming each that has not.
#
# The commits up to SINCE were made before the check was, and some carry no
# sign-off. History is not rewritten to give them one, so the check starts
# after the last of them.
set -euo pipefail

cd "$(dirname "$0")/../.."

since=971be3d4e34a21d471abf93e1f33c8121fbf26d1

if ! git cat-file -e "${since}^{commit}" 2>/dev/null; then
  echo "::error::signed-off: ${since} is not in this clone, so the commits since it cannot be listed; fetch the whole history"
  exit 1
fi

missing=0
while IFS= read -r commit; do
  signer="$(git log -1 --format='%(trailers:key=Signed-off-by,valueonly)' "$commit")"
  if ! grep -Eq '^.+ <[^<> ]+@[^<> ]+>$' <<<"$signer"; then
    echo "::error::$(git log -1 --format='%h %s' "$commit") has no \`Signed-off-by: Name <address>\` line; commit with \`git commit -s\`"
    missing=1
  fi
done < <(git rev-list "${since}..HEAD")
exit "$missing"
