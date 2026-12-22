#!/usr/bin/env bash
# Publishes @nightworksio/lunarlight-web to GitHub Packages from a
# web-v<version> tag that web.sh --commit made: bundle-publish.sh, which says
# how, for `web`. web-publish.yml runs it.
#
# usage: web-publish.sh pack <tag> | web-publish.sh publish <tarball> [--dry-run]
set -euo pipefail

exec "$(dirname "$0")/bundle-publish.sh" web "$@"
