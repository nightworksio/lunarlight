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
#
# Where LEDGER names a file, it holds the commits found to build, so that a
# run cancelled or timed out hands what it answered to the next (ci.yml
# keeps the file in the Actions cache). Whether a commit builds cannot
# change, so a commit the ledger holds is not built again. A commit enters
# it only once cargo check passed at it, so the ledger passes no commit that
# was not built. A failure is never kept, since an interrupted check or the
# network fails as a broken commit does: a commit that failed is built again
# by every run whose range holds it, and named by each that finds it broken.
# The first line is the question asked, the command and the environment
# cargo reads from outside the commit, and a ledger that asked another is
# dropped. It keeps the commits of the range alone, so it is never larger
# than the range.
set -euo pipefail

cd "$(dirname "$0")/../.."

list=false
if [[ "${1:-}" == --list ]]; then
  list=true
  shift
fi
base="${1:?usage: commits.sh [--list] <base>}"
ledger="${LEDGER:-}"

# What the workspace builds from.
inputs=(Cargo.toml Cargo.lock rust-toolchain.toml .cargo crates)
check=(cargo check --workspace --all-targets --all-features --locked)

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

# The ledger of this question, of this range's commits alone. A commit's
# hash fixes its tree, the toolchain it pins included, so what is left to
# change the answer is the command and the environment.
if [[ -n "$ledger" ]]; then
  outside="$(env | LC_ALL=C grep -E '^(RUSTFLAGS|CARGO_ENCODED_RUSTFLAGS|RUSTUP_TOOLCHAIN|RUSTC|RUSTC_WRAPPER|RUSTC_WORKSPACE_WRAPPER|CARGO_BUILD_[A-Z_]+|CARGO_PROFILE_[A-Z0-9_]+|CARGO_TARGET_[A-Z0-9_]+_(RUSTFLAGS|LINKER))=' | LC_ALL=C sort | tr '\n' ' ' || true)"
  question="# ${check[*]}${outside:+ ${outside% }}"
  kept="$(mktemp)"
  if [[ -f "$ledger" && "$(head -n 1 "$ledger")" == "$question" ]]; then
    for commit in ${chosen[@]+"${chosen[@]}"}; do
      if grep -qFx "$commit" "$ledger"; then echo "$commit" >> "$kept"; fi
    done
  fi
  { echo "$question"; cat "$kept"; } > "${ledger}.new"
  rm -f "$kept"
  mv "${ledger}.new" "$ledger"
fi

if [[ "${#chosen[@]}" -eq 0 ]]; then
  echo "commits: no commit after ${base} changed what the workspace builds from"
  exit 0
fi

here="$(git rev-parse HEAD)"
trap 'git checkout -q "$here"' EXIT
failed=()
earlier=0
for commit in "${chosen[@]}"; do
  if [[ -n "$ledger" ]] && grep -qFx "$commit" "$ledger"; then
    earlier=$((earlier + 1))
    continue
  fi
  echo "::group::commits: $(git log -1 --format='%h %s' "$commit")"
  git checkout -q "$commit"
  if "${check[@]}"; then
    if [[ -n "$ledger" ]]; then echo "$commit" >> "$ledger"; fi
  else
    failed+=("$commit")
  fi
  echo "::endgroup::"
done
if [[ "$earlier" -gt 0 ]]; then
  echo "commits: ${earlier} of the ${#chosen[@]} commits built in an earlier run, as the ledger holds"
fi
for commit in ${failed[@]+"${failed[@]}"}; do
  echo "::error::$(git log -1 --format='%h %s' "$commit") does not build"
done
[[ "${#failed[@]}" -eq 0 ]]
