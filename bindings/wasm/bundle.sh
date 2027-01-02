#!/usr/bin/env bash
# Builds one of the packages an application installs whole,
# @nightworksio/lunarlight-<bundle>: the module built for it, the packages
# its entries in bindings/wasm/<bundle>/src name bundled with everything
# they depend on, their declarations, and SHA256SUMS of every file, into
# target/lunarlight-<bundle>, and prints that directory. The package needs
# no Rust, no checkout and no other package.
#
#   auth   sign-in, whole (ADR-0015): the module built with `auth`, which
#          carries webhook whole.
#   web    what the web sends an application and what it pushes back:
#          webhook whole, so the module built with `webhook-id-token` and
#          `webhook-sign`, openid, which `webhook-id-token` carries, and
#          webpush, ip and url, which are pure TypeScript and have no
#          engine in the module.
#
# With a version, the package is that version: release.sh builds it so
# from the release's tag, in CI, and attaches it. Without one it is the
# version its package.json in bindings/wasm/<bundle> says, which no release
# carries.
#
# It needs what build.sh needs, and node and pnpm, with the TypeScript
# packages installed.
#
# usage: bundle.sh <auth|web> [<version>]
set -euo pipefail

cd "$(dirname "$0")/../.."

usage="usage: bundle.sh <auth|web> [<version>]"
bundle="${1:?$usage}"
case "$bundle" in
  auth) features=auth ;;
  web) features=webhook-id-token,webhook-sign ;;
  *)
    echo "$usage" >&2
    exit 1
    ;;
esac
if [[ $# -gt 2 ]]; then
  echo "$usage" >&2
  exit 1
fi
version=()
if [[ $# -eq 2 ]]; then
  if [[ ! "$2" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]; then
    echo "\"${2}\" is no version X.Y.Z" >&2
    exit 1
  fi
  version=("$2")
fi

built="$(bindings/wasm/build.sh "$features")"
out="target/lunarlight-${bundle}"
# Beside the module, from where bundle.ts takes them with it.
.github/scripts/third_party.py bindings/wasm/Cargo.toml wasm32-unknown-unknown "$features" \
  > "${built}/NOTICE-THIRD-PARTY.txt"
node packages/ts/tools/bundle.ts "$bundle" "$built" "$out" ${version[@]+"${version[@]}"} >&2

size="$(gzip -9 -c "${out}/engines_bg.wasm" | wc -c | tr -d ' ')"
echo "wasm ${bundle}: ${size} bytes gzipped" >&2

echo "$out"
