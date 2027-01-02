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
  local component="$1"
  [[ -z "${VECTORS_ONLY+set}" || " ${VECTORS_ONLY} " == *" ${component} "* ]]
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

# The component whose vectors a crate's runner answers: its own, or where
# it has none, the port's that an adapter `<component>-<adapter>` carries
# out, as crypto-native answers crypto's.
answers() {
  local name="$1"
  while [[ "$(count "$name")" -eq 0 && "$name" == *-* ]]; do
    name="${name%-*}"
  done
  echo "$name"
}

for runner in crates/lunarlight-*/tests/vectors.rs; do
  [[ -f "$runner" ]] || continue
  crate="$(basename "$(dirname "$(dirname "$runner")")")"
  component="${crate#lunarlight-}"
  port="$(answers "$component")"
  if [[ "$(count "$port")" -eq 0 ]]; then
    refuse "${runner} exists, and vectors/${component} holds no vector for it to run"
    continue
  fi
  # nextest fails a run that selects no test, so an empty runner fails too.
  # An adapter's runner runs where its own crate or its port's vectors are
  # reached.
  chosen "$component" || chosen "$port" || continue
  run "rust ${component}" cargo nextest run --locked --no-fail-fast -p "$crate" --all-features --test vectors
done

# The bridge answers every vector of the engines it carries through its
# surface of JSON and bytes, as every binding over it hands them across.
run "bindings/bridge" cargo nextest run --locked --no-fail-fast -p lunarlight-bridge --all-features --test vectors

# The C ABI answers the same vectors with the bridge's own runners, each
# request lent and each answer read back as a C caller does.
run "bindings/c" cargo nextest run --locked --no-fail-fast -p lunarlight-c --all-features --test vectors

# A package that holds one family of a component's calls, `<component>-<family>`,
# has no vectors of its own: where it defines a `vectors` script, it runs its
# share of its component's, which its component's package passes over.
for manifest in packages/ts/*/package.json; do
  [[ -f "$manifest" ]] || continue
  package="$(dirname "$manifest")"
  component="$(basename "$package")"
  port="$(answers "$component")"
  if [[ "$(count "$component")" -gt 0 ]]; then
    if ! grep -q '"vectors"' "$manifest"; then
      refuse "vectors/${component} holds vectors, and ${manifest} defines no \`vectors\` script"
      continue
    fi
  elif [[ "$(count "$port")" -eq 0 ]] || ! grep -q '"vectors"' "$manifest"; then
    continue
  fi
  chosen "$component" || chosen "$port" || continue
  run "ts ${component}" pnpm --dir "$package" run vectors
done

# ext-lunarlight, the Python packages, the Go module, the Swift package and
# the JVM packages are not run here: each builds against its own toolchain,
# so `just php-ext`, `just python vectors`, `just go wasm vectors`, `just
# swift engine vectors` and `just jvm wasm check` run their vectors, in CI
# too.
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
