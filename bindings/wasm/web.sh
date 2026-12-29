#!/usr/bin/env bash
# Builds @nightworksio/lunarlight-web, the one package of webhook, webpush,
# ip and url an application installs, into target/lunarlight-web, at the
# version given if one is: bundle.sh, which says how, for `web`.
#
# usage: web.sh [<version>]
set -euo pipefail

exec "$(dirname "$0")/bundle.sh" web "$@"
