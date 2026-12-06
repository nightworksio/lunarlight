#!/usr/bin/env bash
# Runs the shared vectors through every implementation that exists, and
# fails if one of them fails. vectors/README.md says how an implementation
# is found and what counts as a failure.
#
# An implementation that does not exist yet is not a failure. One that
# exists and cannot run is: a missing tool, a missing runner and a runner
# that reads nothing all fail here rather than pass unseen.
set -uo pipefail

cd "$(dirname "$0")/.." || exit 1

ran=0
failed=0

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
  run "rust ${component}" cargo nextest run --locked -p "$crate" --all-features --test vectors
done

for manifest in packages/php/*/composer.json; do
  [[ -f "$manifest" ]] || continue
  package="$(dirname "$manifest")"
  component="$(basename "$package")"
  [[ "$(count "$component")" -gt 0 ]] || continue
  if ! grep -q '"vectors"' "$manifest"; then
    refuse "vectors/${component} holds vectors, and ${manifest} defines no \`vectors\` script"
    continue
  fi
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
  run "ts ${component}" pnpm --dir "$package" run vectors
done

# ext-lunarlight is not run here: it is a workspace of its own, which builds
# against a PHP with php-config and against libclang, so `just php-ext` and a
# CI job of its own run its vectors.
binding=bindings/wasm
if [[ -d "$binding" ]]; then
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
if [[ "$ran" -eq 0 ]]; then
  echo "vectors: no implementation exists yet, so nothing was run"
else
  echo "vectors: ${ran} implementation(s) passed"
fi
