#!/usr/bin/env bash
# Runs the shared vectors through every implementation that exists, and
# fails if one of them fails. vectors/README.md says how an implementation
# is found and what counts as a failure.
#
# An implementation that does not exist yet is not a failure. One that
# exists and cannot run is: a missing tool, a missing runner and a runner
# that reads nothing all fail here rather than pass unseen.
#
# Where VECTORS_ONLY is set, the implementations of the components it names,
# space separated, are the ones run, and the wasm build where it names any:
# CI sets it to what a push reaches (`lunarlight-arch affected`). Every
# component's runners are still looked for, so a missing one fails all the
# same.
set -uo pipefail

cd "$(dirname "$0")/.." || exit 1

ran=0
failed=0

# The PHP packages below every layer: what the packages share among
# themselves, which is no twin of the crate of its name, so none runs
# vectors. The packages' rule test holds this list to its own.
php_below_every_layer="bytes"

refuse() {
  echo "vectors: $1" >&2
  failed=$((failed + 1))
}

run() {
  local label="$1"
  shift
  echo "vectors: ${label}"
  ran=$((ran + 1))
  if ! "$@"; then
    refuse "${label} failed"
  fi
}

# Whether a component's implementations are run.
chosen() {
  [[ -z "${VECTORS_ONLY+set}" || " ${VECTORS_ONLY} " == *" $1 "* ]]
}

# How many vectors a component has.
count() {
  local component="$1"
  if [[ -d "vectors/${component}" ]]; then
    find "vectors/${component}" -type f -name '*.json' | wc -l | tr -d ' '
  else
    echo 0
  fi
}

# A vector is read by the Rust crate at least: one that no runner reads is
# refused.
for directory in vectors/*/; do
  [[ -d "$directory" ]] || continue
  component="$(basename "$directory")"
  if [[ "$(count "$component")" -gt 0 && ! -f "crates/lunarlight-${component}/tests/vectors.rs" ]]; then
    refuse "vectors/${component} holds $(count "$component") vector(s), and crates/lunarlight-${component}/tests/vectors.rs does not exist to run them"
  fi
done

for runner in crates/lunarlight-*/tests/vectors.rs; do
  [[ -f "$runner" ]] || continue
  crate="$(basename "$(dirname "$(dirname "$runner")")")"
  component="${crate#lunarlight-}"
  if [[ "$(count "$component")" -eq 0 ]]; then
    refuse "${runner} exists, and vectors/${component} holds no vector for it to run"
    continue
  fi
  # nextest fails a run that selects no test, so an empty runner fails too.
  # The crate's build.rs names its vector directory to cargo, so a vector
  # added since the last build is built into the runner before it runs.
  chosen "$component" || continue
  run "rust ${component}" cargo nextest run --locked -p "$crate" --all-features --test vectors
done

# The bridge answers every vector of the engines it carries through its
# surface of JSON and bytes, as every binding over it hands them across.
run "bindings/bridge" cargo nextest run --locked -p lunarlight-bridge --all-features --test vectors

for manifest in packages/php/*/composer.json; do
  [[ -f "$manifest" ]] || continue
  package="$(dirname "$manifest")"
  component="$(basename "$package")"
  [[ "$(count "$component")" -gt 0 ]] || continue
  [[ " ${php_below_every_layer} " != *" ${component} "* ]] || continue
  if ! grep -q '"vectors"' "$manifest"; then
    refuse "vectors/${component} holds vectors, and ${manifest} defines no \`vectors\` script"
    continue
  fi
  chosen "$component" || continue
  run "php ${component}" composer --working-dir="$package" run-script vectors
done

for manifest in packages/ts/*/package.json; do
  [[ -f "$manifest" ]] || continue
  package="$(dirname "$manifest")"
  component="$(basename "$package")"
  [[ "$(count "$component")" -gt 0 ]] || continue
  if ! grep -q '"vectors"' "$manifest"; then
    refuse "vectors/${component} holds vectors, and ${manifest} defines no \`vectors\` script"
    continue
  fi
  chosen "$component" || continue
  run "ts ${component}" pnpm --dir "$package" run vectors
done

# ext-lunarlight is not run here: it is a workspace of its own, which builds
# against a PHP with php-config and against libclang, so `just php-ext` and a
# CI job of its own run its vectors.
binding=bindings/wasm
if [[ -d "$binding" && ( -z "${VECTORS_ONLY+set}" || -n "${VECTORS_ONLY// /}" ) ]]; then
  if [[ -x "${binding}/vectors.sh" ]]; then
    run "${binding}" "${binding}/vectors.sh"
  else
    refuse "${binding} exists, and ${binding}/vectors.sh does not exist to run the vectors through it"
  fi
fi

if [[ "$failed" -gt 0 ]]; then
  echo "vectors: ${failed} failure(s) across ${ran} implementation(s) run" >&2
  exit 1
fi
if [[ "$ran" -eq 0 && -n "${VECTORS_ONLY+set}" ]]; then
  echo "vectors: VECTORS_ONLY names no component with an implementation, so nothing was run"
elif [[ "$ran" -eq 0 ]]; then
  echo "vectors: no implementation exists yet, so nothing was run"
else
  echo "vectors: ${ran} implementation(s) passed"
fi
