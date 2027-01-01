#!/usr/bin/env bash
# Gives nightworksio/ext-lunarlight the release of TAG, with the archives
# of the extension, which PIE downloads from the release of the repository
# Packagist names (release.yml's packagist-publish).
#
# usage: pie.sh verify <directory>    the directory holds the archives every
#                                     release builds and nothing else, each
#                                     with the attestation release.yml made
#                                     of it at TAG
#        pie.sh release <directory>   the release made on the tag, or left
#                                     where it is there, with each archive
#
# The archives are the ext jobs' artifacts of this run, never files of a
# release, which can be replaced. The repository holds the tag already
# (mirror.sh). Each archive is attached once, and is these very bytes or the
# script fails (attach.sh). For `verify` GH_TOKEN is the run's own token;
# for `release` one that may write that repository's releases alone.
set -euo pipefail

cd "$(dirname "$0")/../.."

usage="usage: pie.sh <verify|release> <directory>"
what="${1:?$usage}"
from="${2:?$usage}"
tag="${TAG:?TAG names the release}"

# What the ext jobs build: PHP 8.4 and 8.5 on Linux on both processors, for
# a PHP built with threads and one without, and on macOS on arm64 (the
# matrix of release.yml's ext job, which test_publish.py holds this to).
expected() {
  local php platform
  for php in 8.4 8.5; do
    for platform in x86_64-linux-glibc x86_64-linux-glibc-zts arm64-linux-glibc arm64-linux-glibc-zts \
      arm64-darwin-bsdlibc; do
      printf 'php_lunarlight-%s_php%s-%s.zip\n' "$tag" "$php" "$platform" | tr '[:upper:]' '[:lower:]'
    done
  done | LC_ALL=C sort
}

case "$what" in
  verify)
    found="$(cd "$from" && find . -type f | sed 's|^\./||' | LC_ALL=C sort)"
    if [[ "$found" != "$(expected)" ]]; then
      echo "pie: ${from} holds other files than the archives a release builds:" >&2
      diff <(expected) <(printf '%s\n' "$found") >&2 || true
      exit 1
    fi
    while IFS= read -r archive; do
      gh attestation verify "${from}/${archive}" --repo "${GITHUB_REPOSITORY:-nightworksio/lunarlight}" \
        --signer-workflow "${GITHUB_REPOSITORY:-nightworksio/lunarlight}/.github/workflows/release.yml" \
        --source-ref "refs/tags/${tag}" > /dev/null
      echo "pie: ${archive} was built by release.yml at ${tag}"
    done < <(expected)
    ;;
  release)
    export GH_REPO=nightworksio/ext-lunarlight
    archives=()
    while IFS= read -r archive; do archives+=("${from}/${archive}"); done < <(expected)
    candidate=()
    [[ "$tag" != *-rc.* ]] || candidate=(--prerelease)
    if ! gh release view "$tag" > /dev/null 2>&1; then
      gh release create "$tag" --verify-tag ${candidate[@]+"${candidate[@]}"} --title "ext-lunarlight ${tag}" \
        --notes "ext-lunarlight ${tag}, as https://github.com/nightworksio/lunarlight/releases/tag/${tag} builds it. Install it with \`pie install nightworksio/ext-lunarlight\`."
    fi
    .github/scripts/attach.sh "${archives[@]}"
    echo "pie: ${GH_REPO} ${tag} holds ${#archives[@]} archives"
    ;;
  *)
    echo "$usage" >&2
    exit 2
    ;;
esac
