#!/usr/bin/env bash
# Builds @nightworksio/lunarlight-auth: the module with `auth`, the packages
# of sign-in bundled with everything they depend on, their declarations,
# and SHA256SUMS of every file, into target/lunarlight-auth, and prints that
# directory. The package needs no Rust, no checkout and no other package.
#
# With `--commit <tag>`, it then commits the package, alone at the root of
# a tree of its own, as a commit with no parent, and tags it <tag> locally:
# a sign-in service installs it from that tag, as
# `git+https://…/lunarlight.git#<tag>`. The working tree, the index and
# every branch are left as they were; nothing is pushed.
#
# It needs what build.sh needs, and node and pnpm, with the TypeScript
# packages installed.
#
# usage: auth.sh [--commit <tag>]
set -euo pipefail

cd "$(dirname "$0")/../.."

# A tag names the version it is of, after its `auth-v`: auth-v0.1.0 is 0.1.0.
tagged_version=()
if [[ "${1:-}" == "--commit" ]]; then
  tagged="${2:?usage: auth.sh [--commit <tag>]}"
  tagged_version=("${tagged#auth-v}")
fi

built="$(bindings/wasm/build.sh auth)"
out="target/lunarlight-auth"
node packages/ts/tools/auth.ts "$built" "$out" ${tagged_version[@]+"${tagged_version[@]}"} >&2

size="$(gzip -9 -c "${out}/engines_bg.wasm" | wc -c | tr -d ' ')"
echo "wasm auth: ${size} bytes gzipped" >&2

if [[ "${1:-}" == "--commit" ]]; then
  tag="${2:?usage: auth.sh [--commit <tag>]}"
  if git rev-parse -q --verify "refs/tags/${tag}" > /dev/null; then
    echo "the tag ${tag} is taken" >&2
    exit 1
  fi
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
  commit="$(git commit-tree ${signed[@]+"${signed[@]}"} "$tree" -m "build(wasm): @nightworksio/lunarlight-auth ${version}" -m "Built by bindings/wasm/auth.sh from $(git rev-parse HEAD).")"
  git tag -m "@nightworksio/lunarlight-auth ${version}" "$tag" "$commit"
  echo "tagged ${tag} at ${commit}" >&2
fi

echo "$out"
