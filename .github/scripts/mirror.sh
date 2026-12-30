#!/usr/bin/env bash
# Writes a package into the repository of its own that it is published from,
# as one commit on main and its tag: a Go module, a SwiftPM package and a
# Composer package (the PHP library, lunarlight-php, and the extension PIE
# installs, ext-lunarlight) are each read at a tag of a repository that
# holds nothing else, with its manifest at the root.
#
# usage: mirror.sh <directory> <lunarlight-go|lunarlight-swift|lunarlight-php|ext-lunarlight> <tag>
#
# KEY is a deploy key of that repository alone, which ssh reads from a file
# only this user may. Main and the tag are pushed together or not at all. A
# tag that is there already is left: where it holds these very files the
# script ends well, so a run can be started again, and where it holds others
# it fails, as a version that was taken once is never another.
#
# With DRY_RUN=1 it says what it would write, and needs no key.
set -euo pipefail

usage="usage: mirror.sh <directory> <lunarlight-go|lunarlight-swift|lunarlight-php|ext-lunarlight> <tag>"
from="$(cd "${1:?$usage}" && pwd)"
repository="${2:?$usage}"
tag="${3:?$usage}"
case "$repository" in
  lunarlight-go | lunarlight-swift | lunarlight-php | ext-lunarlight) ;;
  *)
    echo "mirror: ${repository} is no repository a package is published from" >&2
    exit 2
    ;;
esac

if [[ "${DRY_RUN:-}" == 1 ]]; then
  echo "mirror: would write these files as github.com/nightworksio/${repository} at ${tag}"
  (cd "$from" && find . -type f | LC_ALL=C sort | while IFS= read -r file; do
    printf '%10d  %s\n' "$(wc -c < "$file")" "${file#./}"
  done)
  exit 0
fi

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
(umask 077 && printf '%s\n' "${KEY:?KEY is the deploy key of ${repository}}" > "${scratch}/key")
unset KEY
export GIT_SSH_COMMAND="ssh -i ${scratch}/key -o IdentitiesOnly=yes -o StrictHostKeyChecking=yes"
# Another place is a test's, which has no key to GitHub.
remote="${MIRRORS:-git@github.com:nightworksio}/${repository}.git"

git clone --quiet --depth 1 "$remote" "${scratch}/mirror"
cd "${scratch}/mirror"
git checkout --quiet -B main
git rm -r --quiet --ignore-unmatch -- .
cp -R "${from}/." .
# What a .gitignore of this machine or of the package names is a file of it.
git add --all --force
if [[ -n "$(git ls-remote origin "refs/tags/${tag}")" ]]; then
  git fetch --quiet --depth 1 origin "refs/tags/${tag}"
  if [[ "$(git write-tree)" == "$(git rev-parse 'FETCH_HEAD^{tree}')" ]]; then
    echo "mirror: ${repository} holds these files at ${tag} already"
    exit 0
  fi
  echo "mirror: ${repository} has another ${tag}, and a version is written once" >&2
  exit 1
fi
git -c user.name="github-actions[bot]" -c user.email="41898282+github-actions[bot]@users.noreply.github.com" \
  commit --quiet -m "${repository} ${tag}"
git tag "$tag"
git push --quiet --atomic origin main "refs/tags/${tag}"
echo "mirror: ${repository} is written at ${tag}"
