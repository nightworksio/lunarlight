#!/usr/bin/env bash
# Builds one of the packages an application installs whole,
# @nightworksio/lunarlight-<bundle>: the module built for it, the packages
# its entries in bindings/wasm/<bundle>/src name bundled with everything
# they depend on, their declarations, and SHA256SUMS of every file, into
# target/lunarlight-<bundle>, and prints that directory. The package needs
# no Rust, no checkout and no other package.
#
#   auth   sign-in, whole (ADR-0015): the module built with `auth`.
#   web    what the web sends an application and what it pushes back:
#          webhook whole, so the module built with `webhook-id-token` and
#          `webhook-sign`, and webpush, ip and url, which are pure
#          TypeScript and have no engine in the module.
#
# With `--commit <tag>`, it then commits the package, alone at the root of
# a tree of its own, as a commit with no parent, and tags it <tag> locally:
# an application installs it from that tag, as
# `git+https://…/lunarlight.git#<tag>`, or from GitHub Packages once
# bundle-publish.sh has published the tag. The working tree, the index and
# every branch are left as they were; nothing is pushed.
#
# It needs what build.sh needs, and node and pnpm, with the TypeScript
# packages installed.
#
# usage: bundle.sh <auth|web> [--commit <tag>]
set -euo pipefail

cd "$(dirname "$0")/../.."

usage="usage: bundle.sh <auth|web> [--commit <tag>]"
bundle="${1:?$usage}"
case "$bundle" in
  auth) features=auth ;;
  web) features=webhook-id-token,webhook-sign ;;
  *)
    echo "$usage" >&2
    exit 1
    ;;
esac
if [[ $# -gt 1 && "${2}" != "--commit" ]]; then
  echo "$usage" >&2
  exit 1
fi

# A tag names the bundle and the version it is of: auth-v0.1.0 is 0.1.0 of
# auth, and no tag of one bundle is given another's package.
tagged_version=()
if [[ "${2:-}" == "--commit" ]]; then
  tag="${3:?$usage}"
  if [[ ! "$tag" =~ ^${bundle}-v([0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?)$ ]]; then
    echo "\"${tag}\" is no ${bundle}-v<version> tag" >&2
    exit 1
  fi
  tagged_version=("${BASH_REMATCH[1]}")
  if git rev-parse -q --verify "refs/tags/${tag}" > /dev/null; then
    echo "the tag ${tag} is taken" >&2
    exit 1
  fi
fi

built="$(bindings/wasm/build.sh "$features")"
out="target/lunarlight-${bundle}"
# Beside the module, from where bundle.ts takes them with it.
.github/scripts/third_party.py bindings/wasm/Cargo.toml wasm32-unknown-unknown "$features" \
  > "${built}/NOTICE-THIRD-PARTY.txt"
node packages/ts/tools/bundle.ts "$bundle" "$built" "$out" ${tagged_version[@]+"${tagged_version[@]}"} >&2

size="$(gzip -9 -c "${out}/engines_bg.wasm" | wc -c | tr -d ' ')"
echo "wasm ${bundle}: ${size} bytes gzipped" >&2

if [[ "${2:-}" == "--commit" ]]; then
  # An index of its own, so the one the checkout holds is not touched.
  index="$(mktemp)"
  trap 'rm -f "$index"' EXIT
  rm -f "$index"
  GIT_INDEX_FILE="$index" git -C "$out" --work-tree=. add --all --force .
  tree="$(GIT_INDEX_FILE="$index" git write-tree)"
  version="$(node -p "require('./${out}/package.json').version")"
  # Signed as every commit is, where the checkout signs its commits.
  signed=()
  if [[ "$(git config --bool commit.gpgsign || true)" == true ]]; then
    signed=(-S)
  fi
  commit="$(git commit-tree ${signed[@]+"${signed[@]}"} "$tree" -m "build(wasm): @nightworksio/lunarlight-${bundle} ${version}" -m "Built by bindings/wasm/bundle.sh from $(git rev-parse HEAD).")"
  git tag -m "@nightworksio/lunarlight-${bundle} ${version}" "$tag" "$commit"
  echo "tagged ${tag} at ${commit}" >&2
fi

echo "$out"
