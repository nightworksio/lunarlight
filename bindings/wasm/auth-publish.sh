#!/usr/bin/env bash
# Publishes @nightworksio/lunarlight-auth to GitHub Packages from a
# auth-v<version> tag that auth.sh --commit made: bundle-publish.sh, which says
# how, for `auth`. auth-publish.yml runs it.
#
# usage: auth-publish.sh pack <tag> | auth-publish.sh publish <tarball> [--dry-run]
set -euo pipefail

exec "$(dirname "$0")/bundle-publish.sh" auth "$@"
