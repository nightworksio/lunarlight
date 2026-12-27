#!/usr/bin/env bash
# zizmor over the project it is started in, for the smoke tier of the kit.
#
#   kit-zizmor.sh [<commit>]
#
# Some of its audits ask GitHub: the advisories of the actions the workflows
# use, and what a pinned commit or its tag is. Their answer changes with no
# change to the project, so an advisory published today would fail whatever
# is pushed today. So they are asked where the change since the commit
# touches what zizmor reads, a workflow, an action, Dependabot's
# configuration or zizmor's own, or the pin of zizmor itself: an action comes
# in, or moves, by no other change. Any other change is read offline, by
# every audit that asks nobody. With no commit, or one that is not of this
# history, everything is asked, which is what a scheduled run does.
set -euo pipefail

base="${1:-}"
read_by_zizmor='(^|/)\.github/.*\.ya?ml$|(^|/)action\.ya?ml$|(^|/)zizmor\.ya?ml$|(^|/)\.github/tools\.json$'

if [[ -z "$base" ]] || ! git cat-file -e "${base}^{commit}" 2>/dev/null; then
  echo "kit-zizmor: there is no change to hold it against, so GitHub is asked too"
  exec zizmor .
fi
# Each name as it is and on a line of its own: git writes one with a letter
# outside ASCII between quotes, which would hide how it ends.
changed="$(git diff --no-renames --name-only -z "$base" HEAD | tr '\n\0' '_\n')"
if grep -qE "$read_by_zizmor" <<<"$changed"; then
  echo "kit-zizmor: the change since ${base} touches what zizmor reads, so GitHub is asked too"
  exec zizmor .
fi
echo "kit-zizmor: the change since ${base} touches nothing zizmor reads, so it is read offline"
exec zizmor --offline .
