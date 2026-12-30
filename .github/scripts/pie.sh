#!/usr/bin/env bash
# Gives nightworksio/ext-lunarlight the release of TAG, with the archives
# of the extension, which PIE downloads from the release of the repository
# Packagist names (release.yml's packagist-publish).
#
# usage: pie.sh <directory of php_lunarlight-*.zip>
#
# The repository holds the tag already (mirror.sh), and the release is made
# on it, or left where it is there. Each archive is attached once, and is
# these very bytes or the script fails (attach.sh). GH_TOKEN is a token that
# may write that repository's releases alone, and TAG names the release.
set -euo pipefail

cd "$(dirname "$0")/../.."

from="${1:?usage: pie.sh <directory of php_lunarlight-*.zip>}"
tag="${TAG:?TAG names the release}"
export GH_REPO=nightworksio/ext-lunarlight

shopt -s nullglob
archives=("${from}"/php_lunarlight-*.zip)
if [[ "${#archives[@]}" -eq 0 ]]; then
  echo "pie: ${from} holds no archive of the extension" >&2
  exit 1
fi
if ! gh release view "$tag" > /dev/null 2>&1; then
  gh release create "$tag" --verify-tag --title "ext-lunarlight ${tag}" \
    --notes "ext-lunarlight ${tag}, as https://github.com/nightworksio/lunarlight/releases/tag/${tag} builds it. Install it with \`pie install nightworksio/ext-lunarlight\`."
fi
.github/scripts/attach.sh "${archives[@]}"
echo "pie: ${GH_REPO} ${tag} holds ${#archives[@]} archives"
