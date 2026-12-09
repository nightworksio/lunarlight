#!/usr/bin/env bash
# Every commit after BASE builds (AGENTS.md: the tree builds at every
# commit), not only the last: cargo check over the workspace, every target
# and feature, at each commit that changed what the workspace builds from.
# A commit that changed nothing of it builds as its parent did. Every commit
# is checked even after one fails, the tree is left at the commit it was at,
# and the run fails naming each that did not build.
#
#   commits.sh <base>           check each commit after base
#   commits.sh --list <base>    name them, oldest first, checking nothing
set -euo pipefail

cd "$(dirname "$0")/../.."

list=false
if [[ "${1:-}" == --list ]]; then
  list=true
  shift
fi
base="${1:?usage: commits.sh [--list] <base>}"

# What the workspace builds from.
inputs=(Cargo.toml Cargo.lock rust-toolchain.toml .cargo crates)

chosen=()
while IFS= read -r commit; do
  if [[ -n "$(git diff-tree --no-commit-id --name-only -r -m "$commit" -- "${inputs[@]}")" ]]; then
    chosen+=("$commit")
  fi
done < <(git rev-list --reverse "${base}..HEAD")

if [[ "$list" == true ]]; then
  printf '%s\n' ${chosen[@]+"${chosen[@]}"}
  exit 0
fi
if [[ "${#chosen[@]}" -eq 0 ]]; then
  echo "commits: no commit after ${base} changed what the workspace builds from"
  exit 0
fi

here="$(git rev-parse HEAD)"
trap 'git checkout -q "$here"' EXIT
failed=()
for commit in "${chosen[@]}"; do
  echo "::group::commits: $(git log -1 --format='%h %s' "$commit")"
  git checkout -q "$commit"
  cargo check --workspace --all-targets --all-features --locked || failed+=("$commit")
  echo "::endgroup::"
done
for commit in ${failed[@]+"${failed[@]}"}; do
  echo "::error::$(git log -1 --format='%h %s' "$commit") does not build"
done
[[ "${#failed[@]}" -eq 0 ]]
