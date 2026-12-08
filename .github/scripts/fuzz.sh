#!/usr/bin/env bash
# Runs every fuzz target for a short while, one after the other, and fails
# when any of them found an input its target does not hold: a panic, a
# sanitizer's finding, or an input that takes longer than `slowest` seconds,
# since nothing here may take long over what a stranger sends.
#
# The targets are asked of cargo fuzz, so the next one is run without being
# added here. A target named `<component>_<what>` is given the dictionary
# fuzz/<component>.dict where there is one. Every target runs even after
# one has failed, and the inputs found are left in fuzz/artifacts.
#
# It needs the nightly toolchain, which the sanitizer's flags ask for, and
# cargo-fuzz.
#
# usage: fuzz.sh [<seconds for each target>]
set -euo pipefail

cd "$(dirname "$0")/../.."

seconds="${1:-60}"
slowest=30

# cargo-fuzz builds for the target it was itself built for unless it is
# told another, and the release CI installs is built for musl, whose
# statically linked libc the sanitizer cannot run beside. The targets are
# built for the compiler's own host instead.
host="$(rustc +nightly -vV | sed -n 's/^host: //p')"

targets="$(cargo +nightly fuzz list --fuzz-dir fuzz)"
if [[ -z "$targets" ]]; then
  echo "fuzz: cargo fuzz named no target, so nothing would be run" >&2
  exit 1
fi

failed=()
while IFS= read -r target; do
  options=("-max_total_time=${seconds}" "-timeout=${slowest}")
  dictionary="fuzz/${target%%_*}.dict"
  if [[ -f "$dictionary" ]]; then
    options+=("-dict=${dictionary}")
  fi
  echo "fuzz: ${target} for ${seconds} s"
  cargo +nightly fuzz run --fuzz-dir fuzz --target "$host" "$target" -- "${options[@]}" || failed+=("$target")
done <<<"$targets"

if [[ "${#failed[@]}" -gt 0 ]]; then
  echo "fuzz: these targets found an input, which is in fuzz/artifacts:" >&2
  printf '  %s\n' "${failed[@]}" >&2
  exit 1
fi
