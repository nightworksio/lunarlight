#!/usr/bin/env bash
# Builds each of Moth's hosts for the target it runs on (SPEC 2.4), with
# every warning an error: a native process, what every native host shares,
# the custom handler of Azure Functions and AWS Lambda on the machine's own,
# Workers on wasm32-unknown-unknown, Spin on wasm32-wasip2 and Fastly
# Compute on wasm32-wasip1. A host reaches its runtime, so it is no core
# crate and wasm.sh builds none of them. Each host and its target are asked
# of lunarlight-arch, whose table says them, so a host added there is built
# here and nothing here changes. A host that is a workspace of its own under
# standalone/, as Fastly's is, is built from there, by its own lockfile.
#
# A host whose project `moth new` writes is a library the tests build
# natively, and whose entry is written for its target alone, as a Worker's
# module and a Spin component are, is built for its target as well: its
# example `starter` is that project.
#
# Each is built whatever another said, and the run ends red with a list of
# those that do not build (steps.sh).
set -euo pipefail

cd "$(dirname "$0")/../.."
# shellcheck source=steps.sh
. .github/scripts/steps.sh

hosts=()
while IFS= read -r line; do
  hosts+=("$line")
done < <(cargo run --quiet --locked -p lunarlight-arch -- hosts)

if [[ "${#hosts[@]}" -eq 0 ]]; then
  echo "moth-hosts: lunarlight-arch named no host, so nothing would be built" >&2
  exit 1
fi

built() {
  RUSTFLAGS="-D warnings" cargo build --locked "$@"
}

# The toolchain file installs both wasm32 targets the core crates are
# built for, and Fastly's is added here; adding one that is installed
# does nothing.
built_for() {
  local target="$1"
  shift
  rustup target add "$target"
  built "$@" --target "$target"
}

for line in "${hosts[@]}"; do
  read -r name target <<< "$line"
  apart=()
  if [[ -f "standalone/${name}/Cargo.toml" ]]; then
    apart=(--manifest-path "standalone/${name}/Cargo.toml")
  fi
  if [[ "$target" == host ]]; then
    echo "moth-hosts: ${name} on the host"
    try "${name} on the host" built ${apart[@]+"${apart[@]}"} -p "$name"
  else
    echo "moth-hosts: ${name} for ${target}"
    try "${name} for ${target}" built_for "$target" ${apart[@]+"${apart[@]}"} -p "$name"
    if [[ -f "crates/${name}/tests/starter/field-notes/src/lib.rs" ]] \
      && grep -qx 'name = "starter"' "crates/${name}/Cargo.toml"; then
      echo "moth-hosts: ${name}'s starter for ${target}"
      try "${name}'s starter for ${target}" built -p "$name" --example starter --target "$target"
    fi
  fi
done
tried moth-hosts
