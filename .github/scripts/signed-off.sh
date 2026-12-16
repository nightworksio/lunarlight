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

# These commits hold the owner's `Signed-off-by:` line, but a blank line
# between it and the `Co-Authored-By:` after it puts it outside the
# message's trailer block, so git reads no sign-off from them. History is
# not rewritten to join the two, so the line is read from anywhere in
# their messages, and from the trailers of every other commit.
outside_trailers=(
  2985893269f8d1e67434ae4af301d7e58eefbcb6
  905de5914fc17c7a6e49d61f25b7b93afb0ccfc4
  afe61ab963cd950cefb36307e95c44e753bb5fd1
)

if ! git cat-file -e "${since}^{commit}" 2>/dev/null; then
  echo "::error::signed-off: ${since} is not in this clone, so the commits since it cannot be listed; fetch the whole history"
  exit 1
fi

missing=0
while IFS= read -r commit; do
  if [[ " ${outside_trailers[*]} " == *" ${commit} "* ]]; then
    signer="$(git log -1 --format=%B "$commit" | sed -n 's/^Signed-off-by: //p')"
  else
    signer="$(git log -1 --format='%(trailers:key=Signed-off-by,valueonly)' "$commit")"
  fi
  if ! grep -Eq '^.+ <[^<> ]+@[^<> ]+>$' <<<"$signer"; then
    echo "::error::$(git log -1 --format='%h %s' "$commit") has no \`Signed-off-by: Name <address>\` line; commit with \`git commit -s\`"
    missing=1
  fi
done < <(git rev-list "${since}..HEAD")
exit "$missing"
