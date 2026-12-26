#!/usr/bin/env bash
# Every commit after BASE builds (AGENTS.md: the tree builds at every
# commit), not only the last: cargo check, every target and feature, at each
# commit, over each Cargo workspace the commit changed what builds
# (workspaces.py): the root's, whose members the bridge, the C ABI and the
# wasm module are, and those of their own, such as the PHP and the Python
# extension, the fuzz targets and the crates under standalone/. A workspace whose inputs a
# commit left alone builds as at its parent. Every one is checked even after
# one fails, the tree is left at the commit it was at, and the run fails
# naming each commit that did not build, and where.
#
#   commits.sh <base>           check each commit after base
#   commits.sh --list <base>    name each commit and workspace, oldest first,
#                               checking nothing
#
# The PHP extension builds against a PHP with php-config and against libclang,
# so a range that reaches it fails where no php-config is found, and passes
# over none of it. The workspaces are built one after another: one build keeps
# every core busy, and they share the root's target directory, which cargo
# locks, so what one built of a dependency serves the next and a runner's
# disk holds it once.
#
# Where LEDGER names a file, it holds the commits found to build, each with
# the workspace, so that a run cancelled or timed out hands what it answered
# to the next (ci.yml keeps the file in the Actions cache). Whether a commit
# builds cannot change, so what the ledger holds is not built again. A line
# enters it only once cargo check passed there, so the ledger passes nothing
# that was not built. A failure is never kept, since an interrupted check or
# the network fails as a broken commit does: a commit that failed is built
# again by every run whose range holds it, and named by each that finds it
# broken. The first line is the question asked, the command and the
# environment cargo reads from outside the commit, and a ledger that asked
# another is dropped. It keeps the commits of the range alone, so it is never
# larger than the range.
set -euo pipefail

cd "$(dirname "$0")/../.."

list=false
if [[ "${1:-}" == --list ]]; then
  list=true
  shift
fi
base="${1:?usage: commits.sh [--list] <base>}"
ledger="${LEDGER:-}"

check=(cargo check --workspace --all-targets --all-features --locked)

# Read before any commit is checked out, by the script of the last one. A
# line is a commit and a workspace.
commits="$(git rev-list --reverse --end-of-options "${base}..HEAD")"
listed="$(python3 .github/scripts/workspaces.py <<<"$commits")"
if [[ "$list" == true ]]; then
  if [[ -n "$listed" ]]; then echo "$listed"; fi
  exit 0
fi

chosen=()
while IFS= read -r each; do
  if [[ -n "$each" ]]; then chosen+=("$each"); fi
done <<<"$listed"
if [[ "$listed" == *" bindings/php"* ]]; then
  # shellcheck source=../../bindings/php/toolchain.sh
  . bindings/php/toolchain.sh
  needs_php_config
  finds_libclang
fi

# The ledger of this question, of this range's commits alone. A commit's
# hash fixes its tree, the toolchain it pins included, so what is left to
# change the answer is the command and the environment.
if [[ -n "$ledger" ]]; then
  outside="$(env | LC_ALL=C grep -E '^(RUSTFLAGS|CARGO_ENCODED_RUSTFLAGS|RUSTUP_TOOLCHAIN|RUSTC|RUSTC_WRAPPER|RUSTC_WORKSPACE_WRAPPER|CARGO_BUILD_[A-Z_]+|CARGO_PROFILE_[A-Z0-9_]+|CARGO_TARGET_[A-Z0-9_]+_(RUSTFLAGS|LINKER))=' | LC_ALL=C sort | tr '\n' ' ' || true)"
  question="# in each workspace: ${check[*]}${outside:+ ${outside% }}"
  kept="$(mktemp)"
  if [[ -f "$ledger" && "$(head -n 1 "$ledger")" == "$question" ]]; then
    for each in ${chosen[@]+"${chosen[@]}"}; do
      if grep -qFx "$each" "$ledger"; then echo "$each" >> "$kept"; fi
    done
  fi
  { echo "$question"; cat "$kept"; } > "${ledger}.new"
  rm -f "$kept"
  mv "${ledger}.new" "$ledger"
fi

if [[ "${#chosen[@]}" -eq 0 ]]; then
  echo "commits: no commit after ${base} changed what a workspace builds from"
  exit 0
fi

target="${CARGO_TARGET_DIR:-target}"
[[ "$target" == /* ]] || target="${PWD}/${target}"
here="$(git rev-parse HEAD)"
trap 'git checkout -q "$here"' EXIT
failed=()
earlier=0
for each in "${chosen[@]}"; do
  if [[ -n "$ledger" ]] && grep -qFx "$each" "$ledger"; then
    earlier=$((earlier + 1))
    continue
  fi
  commit="${each%% *}"
  workspace="${each#* }"
  echo "::group::commits: $(git log -1 --format='%h %s' "$commit") (${workspace})"
  git checkout -q "$commit"
  # From inside the workspace, by its own cargo configuration.
  if (cd "$workspace" && "${check[@]}" --target-dir "$target"); then
    if [[ -n "$ledger" ]]; then echo "$each" >> "$ledger"; fi
  else
    failed+=("$each")
  fi
  echo "::endgroup::"
done
if [[ "$earlier" -gt 0 ]]; then
  echo "commits: ${earlier} of the ${#chosen[@]} builds passed in an earlier run, as the ledger holds"
fi
for each in ${failed[@]+"${failed[@]}"}; do
  echo "::error::$(git log -1 --format='%h %s' "${each%% *}") does not build in ${each#* }"
done
[[ "${#failed[@]}" -eq 0 ]]
