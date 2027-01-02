#!/usr/bin/env bash
# Each crate checked by itself, once for each of its features (SPEC 2.1:
# take what you need). Every other gate builds the workspace at once, where
# cargo gives a shared dependency the features any member asks of it. A
# crate that leans on a feature a sibling turned on, `serde/derive` or
# `jiff/serde`, passes them all and fails for whoever takes it alone.
#
# Each build is clippy's, with the workspace's lints and every warning an
# error. What a feature leaves out can leave the rest unused or needlessly
# general: a function whose only arm that reads `self` or fails is behind
# a feature warns with that feature off, which no build of the whole
# workspace, where every feature is on, ever sees.
#
# usage: alone.sh [--on <host|wasm32-unknown-unknown|wasm32-wasip2>]... [<crate>...]
#   Without --on, the host and both wasm32 targets. Without a crate, every
#   crate of the workspace. A wasm32 target takes the core crates among
#   them, which lunarlight-arch names, as wasm.sh does.
#
# cargo hack runs clippy on a crate without its features, with each one
# alone, and with all of them. It goes on past one that fails and ends by
# naming each that did, `--keep-going`. `--no-dev-deps` leaves out what only the
# tests need, so a test's dependency cannot turn a feature on either. For
# that it takes the dev-dependencies out of every Cargo.toml while it runs
# and puts them back when it ends, so nothing else may read or commit a
# manifest meanwhile. The lockfile is not held to `--locked`: without the
# dev-dependencies it names crates no manifest asks for.
#
# testkit is the crate every other takes as a dev-dependency with a few of
# its features, so on the host its own tests are built with each feature
# too, and its doctests run: a test that reads what one feature brings is
# held to it, and fails a build with fewer where it is not. These builds
# keep the dev-dependencies, which only the tests use and none of which
# turns a feature of testkit on.
set -euo pipefail

cd "$(dirname "$0")/../.."

places=()
crates=()
while [[ "$#" -gt 0 ]]; do
  case "$1" in
    --on)
      places+=("${2:?--on takes host or a wasm32 target}")
      shift 2
      ;;
    -*)
      echo "alone: there is no option ${1}" >&2
      exit 2
      ;;
    *)
      crates+=("$1")
      shift
      ;;
  esac
done
if [[ "${#places[@]}" -eq 0 ]]; then
  places=(host wasm32-unknown-unknown wasm32-wasip2)
fi

members="$(cargo metadata --locked --no-deps --format-version 1 |
  python3 -c 'import json, sys; print("\n".join(sorted(p["name"] for p in json.load(sys.stdin)["packages"])))')"
core="$(cargo run --quiet --locked -p lunarlight-arch -- core)"
if [[ -z "$members" || -z "$core" ]]; then
  echo "alone: the workspace or lunarlight-arch named no crate, so nothing would be checked" >&2
  exit 1
fi
if [[ "${#crates[@]}" -eq 0 ]]; then
  while IFS= read -r name; do
    crates+=("$name")
  done <<<"$members"
fi
for crate in "${crates[@]}"; do
  if ! grep -qx "$crate" <<<"$members"; then
    echo "alone: the workspace has no crate ${crate}" >&2
    exit 2
  fi
done

# Every crate is checked, and the ones that fail are named together at the
# end: the first to fail says nothing of the others.
failed=()
checked=0
for place in "${places[@]}"; do
  target=()
  case "$place" in
    host) ;;
    wasm32-unknown-unknown | wasm32-wasip2) target=(--target "$place") ;;
    *)
      echo "alone: ${place} is not host, wasm32-unknown-unknown or wasm32-wasip2" >&2
      exit 2
      ;;
  esac
  for crate in "${crates[@]}"; do
    if [[ "$place" != host ]] && ! grep -qx "$crate" <<<"$core"; then
      continue
    fi
    echo "alone: ${crate} on ${place}"
    checked=$((checked + 1))
    cargo hack clippy --each-feature --keep-going --no-dev-deps -p "$crate" ${target[@]+"${target[@]}"} -- -D warnings ||
      failed+=("${crate} on ${place}")
    if [[ "$crate" == lunarlight-testkit && "$place" == host ]]; then
      cargo hack clippy --each-feature --keep-going --tests -p "$crate" -- -D warnings ||
        failed+=("${crate}'s tests on ${place}")
      cargo hack test --doc --each-feature --keep-going -p "$crate" ||
        failed+=("${crate}'s doctests on ${place}")
    fi
  done
done

if [[ "$checked" -eq 0 ]]; then
  echo "alone: no crate named is a core crate, so nothing was checked" >&2
  exit 1
fi
if [[ "${#failed[@]}" -gt 0 ]]; then
  echo "alone: these do not build by themselves without a warning:" >&2
  printf '  %s\n' "${failed[@]}" >&2
  exit 1
fi
echo "alone: ${checked} checks, each crate with each of its features"
