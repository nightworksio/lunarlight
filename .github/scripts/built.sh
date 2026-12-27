#!/usr/bin/env bash
# Builds a small app by lunarlight-bundle three ways, as a library, with its
# scripts under a path of their own, and as a binary; serves each by an
# application of Moth (crates/lunarlight-moth-tokio/examples/built.rs), and has
# it opened in the Chrome that is installed, under the policy it is served with
# (crates/lunarlight-shots/tests/built.rs).
#
# It needs the network, for wasm-opt, the wasm32-unknown-unknown target, and
# the wasm-bindgen of the version in Cargo.lock, which wasm-bindgen.sh checks.
# With no Chrome on the PATH the test fails in CI and says that it was skipped
# elsewhere; LUNARLIGHT_CHROME names one that is not on it.
#
# usage: built.sh [--install]
#   --install   install the wasm-bindgen of the right version where it is not
#               the one on the PATH, rather than fail and say so
set -euo pipefail

cd "$(dirname "$0")/../.."

.github/scripts/wasm-bindgen.sh "$@"

app=target/built/app
from=crates/lunarlight-shots/tests/fixtures/notes
rm -rf target/built
mkdir -p "$app/src"
cp "$from/manifest.toml" "$app/Cargo.toml"
cp "$from"/*.rs "$app/src/"
# The versions stay, and what the app does not use goes from its lock file, so
# that the build finds it whole.
cp Cargo.lock "$app/Cargo.lock"
(cd "$app" && cargo metadata --format-version 1 >/dev/null)

cargo build --locked -p lunarlight-bundle
cargo build --locked -p lunarlight-moth-tokio --example built
cargo test --locked -p lunarlight-shots --test built --no-run

# The app of <page>, built into target/built/<way> with <options>.
bundled() {
  local way="$1" page="$2"
  shift 2
  target/debug/lunarlight-bundle --package notes-page --name notes \
    --directory "$app" --page "$from/$page" --asset "$from/icon.svg" --tools target/built-tools \
    --out "target/built/$way" "$@"
}
bundled library index.html
bundled under under.html --under /assets/
bundled binary index.html --bin notes-open

servers=()
trap 'kill "${servers[@]}" 2>/dev/null || true' EXIT
addresses=""
for way in library under binary; do
  said="target/built/$way.said"
  target/debug/examples/built <<<"target/built/$way" 2>"$said" &
  servers+=("$!")
  # It says where it listens within moments, and where it does not in thirty
  # seconds it never will.
  for _ in {1..300}; do
    grep -q "listening on" "$said" && break
    sleep 0.1
  done
  if ! [[ "$(<"$said")" =~ listening\ on\ (127\.0\.0\.1:[0-9]+) ]]; then
    echo "built: the server of $way did not say where it listens:" >&2
    cat "$said" >&2
    exit 1
  fi
  addresses+="$way=http://${BASH_REMATCH[1]}/ "
done

LUNARLIGHT_BUILT="$addresses" \
  cargo test --locked -p lunarlight-shots --test built -- --ignored
