#!/usr/bin/env bash
# Builds @nightworksio/lunarlight-auth, the one package a sign-in service
# installs (ADR-0015), into target/lunarlight-auth, and with
# `--commit <tag>` commits and tags it as auth-v<version>: bundle.sh, which
# says how, for `auth`.
#
# usage: auth.sh [--commit <tag>]
set -euo pipefail

exec "$(dirname "$0")/bundle.sh" auth "$@"
