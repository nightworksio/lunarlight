#!/usr/bin/env bash
# Builds @nightworksio/lunarlight-web, the one package of webhook, webpush,
# ip and url an application installs, into target/lunarlight-web, and with
# `--commit <tag>` commits and tags it as web-v<version>: bundle.sh, which
# says how, for `web`.
#
# usage: web.sh [--commit <tag>]
set -euo pipefail

exec "$(dirname "$0")/bundle.sh" web "$@"
