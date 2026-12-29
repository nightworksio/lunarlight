#!/usr/bin/env bash
# Builds @nightworksio/lunarlight-auth, the one package a sign-in service
# installs (ADR-0015), into target/lunarlight-auth, at the version given
# if one is: bundle.sh, which says how, for `auth`.
#
# usage: auth.sh [<version>]
set -euo pipefail

exec "$(dirname "$0")/bundle.sh" auth "$@"
